# GreenTagCert Contract

## Overview

The `GreenTagCert` contract issues, verifies, and revokes on-chain sustainability certificates anchored to IPFS metadata. When wired to `ProductRegistry` and `Attestation`, issuance enforces that the target product is `Active` and has at least one approved attestation.

## Data Structures

```rust
pub struct CertificateRecord {
    pub id: u64,
    pub product_id: u64,
    pub cert_type: CertType,
    pub issuer: Address,
    pub holder: Address,
    pub issued_at: u64,
    pub expires_at: u64,
    pub revoked_at: u64,
    pub metadata_ipfs_hash: String,
    pub is_revoked: bool,
    pub revocation_reason: String,
}
```

## Entry Points

| Method                                                                      | Auth           | Description                                                |
| --------------------------------------------------------------------------- | -------------- | ---------------------------------------------------------- |
| `initialize(admin)`                                                         | `admin`        | One-time admin initialization                              |
| `transfer_admin(admin, new_admin)`                                          | Stored `admin` | Transfers contract admin role                              |
| `set_product_registry(admin, registry)`                                     | Stored `admin` | Links `ProductRegistry` for active-product enforcement     |
| `set_attestation_contract(admin, attestation)`                              | Stored `admin` | Links `Attestation` to require approved attestation quorum |
| `issue_certificate(issuer, product_id, cert_type, holder, exp, ipfs_hash)`  | `issuer`       | Issues a certificate and returns its sequential `u64` ID   |
| `verify_certificate(certificate_id)`                                        | Read-only      | Returns `true` if certificate exists, unrevoked, unexpired |
| `revoke_certificate(caller, certificate_id, reason)`                        | `issuer`       | Revokes an active certificate                              |
| `get_certificate(certificate_id)`                                           | Read-only      | Returns the `CertificateRecord`                            |
| `get_certificates_for_product(product_id)`                                  | Read-only      | Lists certificates issued for a product                    |
| `get_certificates_by_issuer(issuer)`                                        | Read-only      | Lists certificates issued by an address                    |
