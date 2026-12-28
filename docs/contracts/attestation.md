# Attestation Contract

## Overview

The `Attestation` contract coordinates multi-verifier approval, rejection, dissent recording, and escalation workflows on Stellar Soroban. Records and indexes live in persistent storage with TTL extension.

## Data Structures

```rust
pub struct AttestationRecord {
    pub id: u64,
    pub product_id: u64,
    pub submitter: Address,
    pub verifiers: Vec<Address>,
    pub approvals: Vec<Address>,
    pub rejections: Vec<Address>,
    pub status: AttestationStatus,
    pub evidence_ipfs_hash: String,
    pub submitted_at: u64,
    pub resolved_at: u64,
    pub dissenting_opinions: Vec<DissentingOpinion>,
}
```

## Entry Points

| Method                                                            | Auth              | Description                                                      |
| ----------------------------------------------------------------- | ----------------- | ---------------------------------------------------------------- |
| `initialize(admin)`                                               | `admin`           | One-time admin initialization                                    |
| `transfer_admin(admin, new_admin)`                                | Stored `admin`    | Transfers contract admin role                                    |
| `set_product_registry(admin, registry)`                           | Stored `admin`    | Links `ProductRegistry` for active-product checks                |
| `set_verifier_registry(admin, registry)`                          | Stored `admin`    | Links `VerifierRegistry` for active-verifier & reputation sync   |
| `submit_for_attestation(submitter, product_id, verifiers, ipfs)`  | `submitter`       | Submits evidence; validates active product & active verifiers    |
| `approve_attestation(verifier, attestation_id)`                   | Assigned verifier | Casts approval vote; auto-updates reputation when quorum reached |
| `reject_attestation(verifier, attestation_id, reason)`            | Assigned verifier | Casts rejection vote with dissent; auto-updates reputation       |
| `escalate_attestation(caller, attestation_id, extra_verifiers)`   | `submitter`       | Expands verifier set and raises required quorum                  |
| `has_approved_attestation(product_id)`                            | Read-only         | Returns `true` if product has an approved attestation            |
| `get_attestation(attestation_id)`                                 | Read-only         | Returns a single `AttestationRecord`                             |
| `get_attestations_for_product(product_id)`                        | Read-only         | Lists attestations for a product                                 |
| `get_pending_for_verifier(verifier)`                              | Read-only         | Lists pending/escalated attestations assigned to a verifier      |
