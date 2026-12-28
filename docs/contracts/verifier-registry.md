# VerifierRegistry Contract

## Overview

The `VerifierRegistry` contract manages independent verifiers, real Soroban SAC token staking (e.g., native XLM), cooldown-enforced withdrawals, slashing into an on-chain insurance pool, and reputation scoring. Verifier records, stakes, address lookups, and reputation scores are stored in persistent storage with TTL extension.

## Data Structures

```rust
pub struct VerifierRecord {
    pub id: u64,
    pub verifier: Address,
    pub admin: Address,
    pub name: String,
    pub status: VerifierStatus,
    pub registered_at: u64,
    pub last_active: u64,
}

pub struct StakeRecord {
    pub amount: i128,
    pub locked_until: u64,
    pub withdrawal_requested_at: u64,
    pub cooldown_start: u64,
}
```

## Entry Points

| Method                                                       | Auth                           | Description                                             |
| ------------------------------------------------------------ | ------------------------------ | ------------------------------------------------------- |
| `initialize(admin, stake_token)`                             | `admin`                        | One-time admin and SAC stake-token initialization       |
| `transfer_admin(admin, new_admin)`                           | Stored `admin`                 | Transfers contract admin role                           |
| `set_attestation_contract(admin, attestation_contract)`      | Stored `admin`                 | Authorizes `Attestation` contract to update reputation  |
| `register_verifier(verifier, admin, name, initial_stake)`    | `verifier`                     | Transfers SAC stake into contract and registers verifier|
| `add_stake(verifier, amount)`                                | `verifier`                     | Transfers additional SAC stake into contract            |
| `request_stake_withdrawal(verifier, amount)`                 | `verifier`                     | Starts cooldown for excess stake withdrawal             |
| `complete_stake_withdrawal(verifier)`                        | `verifier`                     | Transfers excess SAC stake back after cooldown          |
| `suspend_verifier(admin, verifier_id)`                       | Stored `admin`                 | Suspends a verifier                                     |
| `reactivate_verifier(admin, verifier_id)`                    | Stored `admin`                 | Reactivates a verifier with sufficient stake            |
| `slash_verifier(admin, verifier_id, amount)`                 | Stored `admin`                 | Slashes stake and contributes tokens to insurance pool  |
| `claim_insurance(admin, recipient, amount)`                  | Stored `admin`                 | Transfers SAC tokens from insurance pool to `recipient` |
| `update_reputation(caller, verifier_id, successful)`         | `admin` or `attestation`       | Updates reputation score by verifier ID                 |
| `update_reputation_by_address(caller, verifier, successful)` | `admin` or `attestation`       | Updates reputation score by verifier address            |
| `is_verifier_active(address)`                                | Read-only                      | Returns `true` if address is registered and `Active`    |
| `get_verifier(verifier_id)` / `get_verifier_by_address(addr)`| Read-only                      | Returns `VerifierRecord`                                |
| `get_verifier_stake(verifier_id)`                            | Read-only                      | Returns `StakeRecord`                                   |
| `get_reputation(verifier_id)` / `get_verifier_rankings()`    | Read-only                      | Returns reputation score(s)                             |
| `get_insurance_pool()`                                       | Read-only                      | Returns insurance pool accounting                       |
