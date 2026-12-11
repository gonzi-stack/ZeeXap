use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

use crate::error::{Result, ZeexapError};

pub const PROBE_TIMEOUT: Duration = Duration::from_millis(250);

pub fn is_free(port: u16) -> bool {
    match TcpListener::bind(("0.0.0.0", port)) {
        Ok(listener) => {
            drop(listener);
            true
        }
        Err(_) => false,
    }
}

pub fn is_listening(port: u16) -> bool {
    match TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), PROBE_TIMEOUT) {
        Ok(stream) => {
            drop(stream);
            true
        }
        Err(_) => false,
    }
}

pub fn find_free(preferred: u16, reserved: &[u16], span: u16) -> Result<u16> {
    let start = preferred.max(1024);
    let end = start.saturating_add(span);

    let mut candidate = start;
    while candidate < end {
        if is_candidate_free(candidate, reserved) {
            return Ok(candidate);
        }

        candidate = candidate.saturating_add(1);
    }

    Err(ZeexapError::NoPortAvailable(preferred))
}

fn is_candidate_free(port: u16, reserved: &[u16]) -> bool {
    if reserved.contains(&port) {
        return false;
    }

    is_free(port)
}

pub fn await_listening(port: u16, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        if is_listening(port) {
            return true;
        }

        if Instant::now() >= deadline {
            return false;
        }

        std::thread::sleep(Duration::from_millis(120));
    }
}

pub fn await_closed(port: u16, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        if !is_listening(port) {
            return true;
        }

        if Instant::now() >= deadline {
            return false;
        }

        std::thread::sleep(Duration::from_millis(120));
    }
}

pub fn probe_url(host: &str, port: u16) -> String {
    format!("http://{host}:{port}/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_free_port_after_occupied_one() {
        let listener = TcpListener::bind(("0.0.0.0", 0)).expect("puerto efimero");
        let busy = listener.local_addr().expect("direccion local").port();

        let found = find_free(busy, &[], 40).expect("puerto alternativo");
        assert_ne!(found, busy);
        assert!(found > busy);
    }

    #[test]
    fn respects_reserved_ports() {
        let start = 24000;
        let free = find_free(start, &[start], 40).expect("puerto alternativo");
        assert_ne!(free, start);
    }

    #[test]
    fn rejects_impossible_span() {
        let result = find_free(65000, &[], 0);
        assert!(result.is_err());
    }
}
