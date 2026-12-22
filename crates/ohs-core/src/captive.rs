//! The rules that make a phone open the hotspot's start page when it joins.

use core::net::Ipv4Addr;

use alloc::string::String;

use crate::{Method, Request, Response};

/// The hotspot's address when the firmware does not choose another.
pub const DEFAULT_ADDRESS: Ipv4Addr = Ipv4Addr::new(192, 168, 4, 1);

/// The start page at [`DEFAULT_ADDRESS`]. Android takes a redirect's `Location` as the sign-in
/// page only when it is a full URL, so a probe answer names the address, not only a path.
pub const DEFAULT_START_PAGE: &str = "http://192.168.4.1/";

/// The paths phones fetch to check for a captive network. On the board, DNS sends every name
/// to the hotspot, so these requests arrive here. Android treats any status from 200 to 399
/// except 204 as a captive network (AOSP NetworkStack, `CaptivePortalProbeResult.isPortalCode`).
/// The Apple and Windows paths are in the list, but their reaction to the redirect is not tested.
pub const PROBE_PATHS: [&str; 7] = [
    // Apple
    "/hotspot-detect.html",
    "/library/test/success.html",
    // Android
    "/generate_204",
    "/gen_204",
    // Windows: the probe file, and the page Windows opens in the browser for sign-in
    "/connecttest.txt",
    "/ncsi.txt",
    "/redirect",
];

/// Why a request belongs to the captive-portal flow instead of an app page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Captive {
    /// A phone checking for a captive network.
    Probe,
    /// A request to a name other than the hotspot's address. DNS sends every name to the
    /// hotspot, so the apps on a joined phone reach it with their own hosts and paths.
    OtherHost,
}

/// Whether a request is part of the captive-portal flow. A probe is checked first.
pub fn classify(request: &Request, address: Ipv4Addr) -> Option<Captive> {
    if request.method == Method::Get && PROBE_PATHS.contains(&request.path) {
        return Some(Captive::Probe);
    }
    let for_another_host = request.host.is_some_and(|host| {
        let name = host.split(':').next().unwrap_or(host);
        name.parse::<Ipv4Addr>() != Ok(address)
    });
    for_another_host.then_some(Captive::OtherHost)
}

/// A redirect to `location`, with no body.
pub fn redirect(location: &'static str) -> Response {
    Response {
        status: 302,
        content_type: "",
        location: Some(location),
        body: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;
    use rstest::rstest;

    #[test]
    fn the_start_page_names_the_default_address() {
        assert_eq!(DEFAULT_START_PAGE, format!("http://{DEFAULT_ADDRESS}/"));
    }

    // The paths are written out, not read from PROBE_PATHS, so a path dropped from the list
    // fails here.
    #[rstest]
    fn each_probe_path_is_a_probe(
        #[values(
            "/hotspot-detect.html",
            "/library/test/success.html",
            "/generate_204",
            "/gen_204",
            "/connecttest.txt",
            "/ncsi.txt",
            "/redirect"
        )]
        path: &str,
    ) {
        assert_eq!(
            classify(&Request::get(path), DEFAULT_ADDRESS),
            Some(Captive::Probe)
        );
    }

    #[test]
    fn a_post_to_a_probe_path_is_not_a_probe() {
        let request = Request {
            method: Method::Post,
            ..Request::get("/generate_204")
        };
        assert_eq!(classify(&request, DEFAULT_ADDRESS), None);
    }

    #[rstest]
    #[case::the_address(Some("192.168.4.1"), None)]
    #[case::the_address_with_a_port(Some("192.168.4.1:80"), None)]
    #[case::upper_case_name(Some("EXAMPLE.COM"), Some(Captive::OtherHost))]
    #[case::ipv6_literal(Some("[::1]:80"), Some(Captive::OtherHost))]
    #[case::no_host(None, None)]
    fn host_forms_are_classified(#[case] host: Option<&str>, #[case] expected: Option<Captive>) {
        let request = Request {
            host,
            ..Request::get("/messages")
        };
        assert_eq!(classify(&request, DEFAULT_ADDRESS), expected);
    }

    #[test]
    fn redirect_has_no_body() {
        let response = redirect("http://192.168.4.1/");
        assert_eq!(response.status, 302);
        assert_eq!(response.content_type, "");
        assert_eq!(response.location, Some("http://192.168.4.1/"));
        assert!(response.body.is_empty());
    }
}
