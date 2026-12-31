use super::*;
use mdns_sd::{IfKind, ServiceDaemon, ServiceInfo};
pub(super) struct Advert(ServiceDaemon, String);
impl Drop for Advert {
    fn drop(&mut self) {
        let _ = self.0.unregister(&self.1);
        let _ = self.0.shutdown();
    }
}
pub(super) fn advertise(ip: Ipv4Addr, id: &str) -> Option<Advert> {
    if ip.is_loopback() {
        return None;
    }
    let name = machine();
    let host = format!("nextbox-{}.local.", &id[..16]);
    let props = [
        ("name", name.as_str()),
        ("id", id),
        ("version", "2"),
        ("path", "/nextbox/v2"),
    ];
    let service = ServiceInfo::new(
        "_nextbox._tcp.local.",
        &format!("Nextbox-{}", &id[..12]),
        &host,
        ip.to_string().as_str(),
        PORT,
        &props[..],
    )
    .ok()?;
    let daemon = ServiceDaemon::new().ok()?;
    let advert = Advert(daemon, service.get_fullname().to_owned());
    advert.0.disable_interface(IfKind::All).ok()?;
    advert.0.enable_interface(IfKind::Addr(ip.into())).ok()?;
    advert.0.register(service).ok()?;
    Some(advert)
}
pub(super) fn interfaces() -> Vec<(Ipv4Addr, Ipv4Addr, String, bool)> {
    let mut list = Vec::new();
    for iface in if_addrs::get_if_addrs().unwrap_or_default() {
        let if_addrs::IfAddr::V4(i) = iface.addr else {
            continue;
        };
        if !i.ip.is_private() || i.netmask.is_unspecified() {
            continue;
        }
        let name = iface.name;
        let lower = name.to_lowercase();
        let virt = [
            "virtual",
            "vethernet",
            "hyper-v",
            "vmware",
            "vbox",
            "wsl",
            "docker",
            "tunnel",
            "tailscale",
            "wireguard",
            "vpn",
            "tap-",
            "zerotier",
            "loopback",
        ]
        .iter()
        .any(|s| lower.contains(*s));
        list.push((i.ip, i.netmask, name, virt));
    }
    // Ask Windows for its preferred route without sending any datagrams.
    let preferred = std::net::UdpSocket::bind("0.0.0.0:0").ok().and_then(|s| {
        s.connect("192.0.2.1:9").ok()?;
        Some(s.local_addr().ok()?.ip())
    });
    list.sort_by_key(|(ip, _, _, v)| (*v, Some(std::net::IpAddr::V4(*ip)) != preferred, *ip));
    list
}
