//! IPv4/IPv6 CIDR parsing and matching with the standard library only.
use std::net::IpAddr;

/// A network such as `10.0.0.0/8` or `2001:db8::/32`; a bare address is a single host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cidr {
  addr: IpAddr,
  prefix: u8,
}

fn bits(addr: IpAddr) -> (u128, u8) {
  match addr {
    IpAddr::V4(v4) => (u32::from(v4) as u128, 32),
    IpAddr::V6(v6) => (u128::from(v6), 128),
  }
}

impl Cidr {
  pub fn parse(value: &str) -> Option<Self> {
    let value = value.trim();
    let (addr, prefix) = match value.split_once('/') {
      Some((addr, prefix)) => (addr, Some(prefix)),
      None => (value, None),
    };
    let addr: IpAddr = addr.parse().ok()?;
    let max = bits(addr).1;
    let prefix = match prefix {
      Some(p) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => p.parse::<u8>().ok()?,
      Some(_) => return None,
      None => max,
    };
    if prefix > max {
      return None;
    }
    // `::ffff:10.0.0.0/104` is the IPv4 network `10.0.0.0/8`.
    if let (IpAddr::V6(_), IpAddr::V4(v4)) = (addr, addr.to_canonical())
      && prefix >= 96
    {
      return Some(Self {
        addr: IpAddr::V4(v4),
        prefix: prefix - 96,
      });
    }
    Some(Self { addr, prefix })
  }

  pub fn contains(
    &self,
    ip: IpAddr,
  ) -> bool {
    let (net, width) = bits(self.addr);
    // IPv4-mapped IPv6 (`::ffff:1.2.3.4`) is the IPv4 address it carries.
    let (candidate, candidate_width) = bits(ip.to_canonical());
    if width != candidate_width {
      return false;
    }
    // Shift by the host bits; a /0 shifts everything away (checked_shr is None at 128).
    let host_bits = u32::from(width - self.prefix);
    match (net.checked_shr(host_bits), candidate.checked_shr(host_bits)) {
      (Some(a), Some(b)) => a == b,
      _ => true,
    }
  }
}

impl std::fmt::Display for Cidr {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    write!(f, "{}/{}", self.addr, self.prefix)
  }
}

#[cfg(test)]
mod tests {
  use super::Cidr;

  fn hit(
    cidr: &str,
    ip: &str,
  ) -> bool {
    Cidr::parse(cidr).unwrap().contains(ip.parse().unwrap())
  }

  #[test]
  fn matches_networks_and_hosts() {
    assert!(hit("10.0.0.0/8", "10.200.1.2"));
    assert!(!hit("10.0.0.0/8", "11.0.0.1"));
    assert!(hit("192.168.1.7", "192.168.1.7"));
    assert!(!hit("192.168.1.7", "192.168.1.8"));
    assert!(hit("10.0.0.5/24", "10.0.0.200"));
    assert!(hit("0.0.0.0/0", "8.8.8.8"));
    assert!(!hit("0.0.0.0/0", "::1"));
    assert!(hit("2001:db8::/32", "2001:db8:ffff::1"));
    assert!(!hit("2001:db8::/32", "2001:db9::1"));
    assert!(hit("::/0", "2001:db8::1"));
    assert!(!hit("::/0", "1.2.3.4"));
  }

  #[test]
  fn ipv4_mapped_ipv6_is_ipv4() {
    assert!(hit("10.0.0.0/8", "::ffff:10.1.2.3"));
    assert!(hit("::ffff:10.0.0.0/104", "10.9.9.9"));
    assert_eq!(
      Cidr::parse("::ffff:10.0.0.0/104").unwrap().to_string(),
      "10.0.0.0/8"
    );
  }

  #[test]
  fn rejects_invalid_input() {
    for bad in [
      "",
      "10.0.0.0/33",
      "::/129",
      "10.0.0/8",
      "10.0.0.0/",
      "10.0.0.0/-1",
      "host",
      "10.0.0.0/8/9",
      "1.2.3.4/ 8",
    ] {
      assert!(Cidr::parse(bad).is_none(), "{bad}");
    }
    assert_eq!(Cidr::parse(" 1.2.3.4 ").unwrap().to_string(), "1.2.3.4/32");
  }
}
