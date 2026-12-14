from __future__ import annotations

PORTAL_DOMAINS: dict[str, frozenset[str]] = {
    "vinted": frozenset(
        {
            "vinted.it", "vinted.fr", "vinted.de", "vinted.es", "vinted.co.uk", "vinted.com",
            "vinted.nl", "vinted.be", "vinted.pt", "vinted.pl", "vinted.at", "vinted.cz",
            "vinted.sk", "vinted.hu", "vinted.ro", "vinted.se", "vinted.dk", "vinted.fi",
            "vinted.lt", "vinted.lu", "vinted.gr", "vinted.hr", "vinted.ie",
        }
    ),
    "ebay": frozenset(
        {
            "ebay.com", "ebay.it", "ebay.de", "ebay.fr", "ebay.es", "ebay.co.uk", "ebay.ie",
            "ebay.at", "ebay.ch", "ebay.be", "ebay.nl", "ebay.pl", "ebay.ca", "ebay.com.au",
            "ebay.com.hk", "ebay.com.sg", "ebay.com.my", "ebay.ph", "ebay.in", "ebay.co.jp",
            "ebay.cn",
        }
    ),
    "airbnb": frozenset(
        {
            "airbnb.com", "airbnb.it", "airbnb.co.uk", "airbnb.fr", "airbnb.de", "airbnb.es",
            "airbnb.pt", "airbnb.nl", "airbnb.be", "airbnb.ch", "airbnb.at", "airbnb.ie",
            "airbnb.pl", "airbnb.se", "airbnb.dk", "airbnb.no", "airbnb.fi", "airbnb.gr",
            "airbnb.cz", "airbnb.hu", "airbnb.ro", "airbnb.hr", "airbnb.ca", "airbnb.com.au",
            "airbnb.co.jp", "airbnb.com.br", "airbnb.mx", "airbnb.co.in", "airbnb.co.nz",
            "airbnb.com.sg", "airbnb.com.hk", "airbnb.com.tw", "airbnb.co.kr", "airbnb.ae",
            "airbnb.co.za",
        }
    ),
}


def is_official_portal_host(host: str, brand: str) -> bool:
    return host.removeprefix("www.") in PORTAL_DOMAINS.get(brand, frozenset())
