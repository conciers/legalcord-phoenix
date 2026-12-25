//! Stands in for Sunbird's web requests in the plugins that make none, so that they don't ask for
//! the permission.

pub enum Method {
    Get,
    Put,
    Post,
}

pub struct Request {
    pub method: Method,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
}

pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

pub async fn fetch(_: Request) -> Result<Response, String> {
    Err("This plugin makes no web requests".to_owned())
}
