use alloc::string::String;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
}

pub struct Request<'a> {
    pub method: Method,
    /// The path without a query string, for example `/messages`.
    pub path: &'a str,
    /// The form body of a POST (`name=value&name=value`). Empty for a GET.
    pub body: &'a str,
    /// The `Host` header. `None` when the request has none, and in the simulator, which
    /// serves every host name.
    pub host: Option<&'a str>,
    /// Who sent the request, for the rate limit on posts.
    pub phone: PhoneKey,
}

impl<'a> Request<'a> {
    pub fn get(path: &'a str) -> Self {
        Request {
            method: Method::Get,
            path,
            body: "",
            host: None,
            phone: PhoneKey::Ip([0, 0, 0, 0]),
        }
    }
}

pub struct Response {
    pub status: u16,
    pub content_type: &'static str,
    /// Set for a redirect.
    pub location: Option<&'static str>,
    pub body: String,
}

/// Who posted: the phone's Wi-Fi MAC from its DHCP lease, or its address without a lease.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PhoneKey {
    Mac([u8; 6]),
    Ip([u8; 4]),
}
