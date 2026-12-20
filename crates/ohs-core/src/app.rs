use crate::{Request, Response};

/// What a hotspot serves: one answer for each request.
pub trait App {
    fn handle(&mut self, request: &Request) -> Response;
}
