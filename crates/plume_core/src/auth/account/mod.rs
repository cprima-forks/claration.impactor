mod login;
mod token;
mod two_factor_auth;

use aes::cipher::BlockModeDecrypt;
use cbc::cipher::{KeyIvInit, block_padding::Pkcs7};
use hmac::{Hmac, KeyInit, Mac};
use reqwest::Response;
use sha2::Sha256;
use srp::ClientVerifier;

use crate::Error;

pub async fn parse_response(
    res: Result<Response, reqwest::Error>,
) -> Result<plist::Dictionary, Error> {
    let res = res?;
    let status = res.status();
    
    if !status.is_success() {
        return Err(Error::GeneralHttpError {
            url: res.url().to_string(),
            status: status.as_u16(),
            // body: res.text().await?,
        })
    }
    
    let text = res.text().await?;
    let res: plist::Dictionary = plist::from_bytes(text.as_bytes())?;
    let res: plist::Value = res.get("Response").unwrap().to_owned();
    match res {
        plist::Value::Dictionary(dict) => Ok(dict),
        _ => Err(crate::Error::Parse),
    }
}

pub fn check_error(res: &plist::Dictionary) -> Result<(), Error> {
    let res = match res.get("Status") {
        Some(plist::Value::Dictionary(d)) => d,
        _ => &res,
    };

    if res.get("ec").unwrap().as_signed_integer().unwrap() != 0 {
        return Err(Error::AuthSrpWithMessage(
            res.get("ec").unwrap().as_signed_integer().unwrap().into(),
            res.get("em").unwrap().as_string().unwrap().to_owned(),
        ));
    }

    Ok(())
}

pub fn decrypt_cbc(usr: &ClientVerifier<Sha256>, data: &[u8]) -> Vec<u8> {
    let extra_data_key = create_session_key(usr, "extra data key:");
    let extra_data_iv = create_session_key(usr, "extra data iv:");
    let extra_data_iv = &extra_data_iv[..16];

    cbc::Decryptor::<aes::Aes256>::new_from_slices(&extra_data_key, extra_data_iv)
        .unwrap()
        .decrypt_padded_vec::<Pkcs7>(&data)
        .unwrap()
}

pub fn create_session_key(usr: &ClientVerifier<Sha256>, name: &str) -> Vec<u8> {
    Hmac::<Sha256>::new_from_slice(&usr.key())
        .unwrap()
        .chain_update(name.as_bytes())
        .finalize()
        .into_bytes()
        .to_vec()
}

/// Names the calling app. Apple's GsService2 is reported to answer -20970
/// when a request does not say which app is asking. This is our own name,
/// not that of an Apple program.
fn add_app_identity(headers: &mut reqwest::header::HeaderMap) {
    use reqwest::header::HeaderValue;

    headers.insert(
        "X-Apple-Client-App-Name",
        HeaderValue::from_static("Greenroom"),
    );
    headers.insert(
        "X-Apple-I-Client-Bundle-Id",
        HeaderValue::from_static("local.greenroom.plumesign"),
    );
}

#[cfg(test)]
mod app_identity_tests {
    //! Captures the requests that really leave the program and checks them.
    //! Nothing goes to Apple and no real account data is used.

    use std::collections::HashMap;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread::JoinHandle;
    use std::time::SystemTime;

    use plist::{Dictionary, Value};

    use crate::auth::anisette_data::AnisetteData;
    use crate::auth::{Account, TEST_GSA_ENDPOINT};

    /// Answers one request per reply and returns what was received.
    fn mock(replies: Vec<Dictionary>) -> (String, JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/grandslam", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            replies
                .into_iter()
                .map(|reply| {
                    let (mut stream, _) = listener.accept().unwrap();
                    let mut request = Vec::new();
                    let mut chunk = [0u8; 4096];
                    loop {
                        let read = stream.read(&mut chunk).unwrap();
                        request.extend_from_slice(&chunk[..read]);
                        let text = String::from_utf8_lossy(&request).to_lowercase();
                        if let Some(end) = text.find("\r\n\r\n") {
                            let length = text
                                .lines()
                                .find_map(|l| l.strip_prefix("content-length:"))
                                .map_or(0, |v| v.trim().parse::<usize>().unwrap());
                            if request.len() >= end + 4 + length {
                                break;
                            }
                        }
                        assert!(read > 0, "request ended early");
                    }
                    let mut body = Vec::new();
                    let mut outer = Dictionary::new();
                    outer.insert("Response".into(), Value::Dictionary(reply));
                    plist::to_writer_xml(&mut body, &outer).unwrap();
                    write!(
                        stream,
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    )
                    .unwrap();
                    stream.write_all(&body).unwrap();
                    String::from_utf8_lossy(&request).to_lowercase()
                })
                .collect()
        });
        TEST_GSA_ENDPOINT.with(|u| *u.borrow_mut() = Some(url.clone()));
        (url, server)
    }

    fn status(code: i64) -> Value {
        let mut status = Dictionary::new();
        status.insert("ec".into(), Value::Integer(code.into()));
        status.insert("em".into(), Value::String("mock".into()));
        Value::Dictionary(status)
    }

    fn refusal() -> Dictionary {
        Dictionary::from_iter([("Status".to_string(), status(-1))])
    }

    fn account() -> Account {
        Account::new_with_anisette(AnisetteData {
            base_headers: HashMap::from([(
                "X-Mme-Client-Info".to_string(),
                "<Test> <Mac OS X;1;1> <com.apple.AuthKit/1 (test)>".to_string(),
            )]),
            generated_at: SystemTime::now(),
            config: Default::default(),
        })
        .unwrap()
    }

    fn assert_identity(requests: &[String]) {
        for request in requests {
            let headers = request.split("\r\n\r\n").next().unwrap();
            assert!(headers.contains("\r\nx-apple-client-app-name: greenroom\r\n"), "{headers}");
            assert!(
                headers.contains("\r\nx-apple-i-client-bundle-id: local.greenroom.plumesign"),
                "{headers}"
            );
        }
    }

    fn run<T>(future: impl std::future::Future<Output = T>) -> T {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(future)
    }

    #[test]
    fn both_password_requests_name_our_app() {
        let challenge = Dictionary::from_iter([
            ("Status".to_string(), status(0)),
            ("s".to_string(), Value::Data(vec![1; 16])),
            ("B".to_string(), Value::Data(vec![2; 256])),
            ("i".to_string(), Value::Integer(1.into())),
            ("c".to_string(), Value::String("mock".into())),
        ]);
        let (_, server) = mock(vec![challenge, refusal()]);

        let result = run(account().login_email_pass("someone@example.invalid", "not-a-password"));

        assert!(result.is_err());
        let requests = server.join().unwrap();
        assert_eq!(requests.len(), 2);
        assert_identity(&requests);
    }

    #[test]
    fn app_token_request_names_our_app() {
        let (_, server) = mock(vec![refusal()]);
        let mut account = account();
        account.spd = Some(Dictionary::from_iter([
            ("adsid".to_string(), Value::String("mock".into())),
            ("GsIdmsToken".to_string(), Value::String("mock".into())),
            ("sk".to_string(), Value::Data(vec![1; 32])),
            ("c".to_string(), Value::Data(vec![1; 8])),
        ]));

        let result = run(account.get_app_token("com.apple.gs.xcode.auth"));

        assert!(result.is_err());
        let requests = server.join().unwrap();
        assert_eq!(requests.len(), 1);
        assert_identity(&requests);
    }
}
