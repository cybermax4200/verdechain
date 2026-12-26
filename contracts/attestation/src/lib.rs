#![no_std]

pub mod dissent;
pub mod escalation;
pub mod types;

use soroban_sdk::{contract, contractimpl, symbol_short, vec as svec, Address, Env, IntoVal, String, Symbol, Vec};

use shared::auth::{
    check_product_active, init_admin, require_stored_admin,
    transfer_admin as transfer_stored_admin,
};
use shared::constants::ATTESTATION_QUORUM;
use shared::errors::Error;
use shared::types::AttestationStatus;

const PRODUCT_REG_KEY: Symbol = symbol_short!("prod_reg");
const VERIFIER_REG_KEY: Symbol = symbol_short!("ver_reg");

use crate::dissent::record_dissent;
use crate::escalation::{escalate_verifiers, BASE_QUORUM};
use crate::types::AttestationRecord;

#[contract]
pub struct AttestationContract;

#[contractimpl]
impl AttestationContract {
    pub fn initialize(env: Env, admin: Address) -> Result<(), Error> {
        init_admin(&env, &admin)
    }

    pub fn transfer_admin(env: Env, admin: Address, new_admin: Address) -> Result<(), Error> {
        transfer_stored_admin(&env, &admin, &new_admin)
    }

    pub fn set_product_registry(env: Env, admin: Address, registry: Address) -> Result<(), Error> {
        require_stored_admin(&env, &admin)?;
        env.storage().instance().set(&PRODUCT_REG_KEY, &registry);
        Ok(())
    }

    pub fn set_verifier_registry(env: Env, admin: Address, registry: Address) -> Result<(), Error> {
        require_stored_admin(&env, &admin)?;
        env.storage().instance().set(&VERIFIER_REG_KEY, &registry);
        Ok(())
    }

    pub fn submit_for_attestation(
        env: Env,
        submitter: Address,
        product_id: u64,
        verifiers: Vec<Address>,
        evidence_ipfs_hash: String,
    ) -> Result<u64, Error> {
        submitter.require_auth();

        if verifiers.len() < BASE_QUORUM {
            return Err(Error::InsufficientVerifiers);
        }

        if evidence_ipfs_hash.is_empty() {
            return Err(Error::InvalidInput);
        }

        if let Some(registry) = env.storage().instance().get::<Symbol, Address>(&PRODUCT_REG_KEY) {
            check_product_active(&env, &registry, product_id)?;
        }

        if let Some(v_registry) = env.storage().instance().get::<Symbol, Address>(&VERIFIER_REG_KEY) {
            for v in verifiers.iter() {
                let active: bool = env.invoke_contract(
                    &v_registry,
                    &Symbol::new(&env, "is_verifier_active"),
                    svec![&env, v.into_val(&env)],
                );
                if !active {
                    return Err(Error::VerifierNotActive);
                }
            }
        }

        let id = Self::next_attestation_id(&env);

        let record = AttestationRecord {
            id,
            product_id,
            submitter: submitter.clone(),
            verifiers: verifiers.clone(),
            approvals: Vec::new(&env),
            rejections: Vec::new(&env),
            status: AttestationStatus::Pending,
            evidence_ipfs_hash: evidence_ipfs_hash.clone(),
            submitted_at: env.ledger().timestamp(),
            resolved_at: 0,
            dissenting_opinions: Vec::new(&env),
        };

        Self::save_attestation(&env, id, &record);
        Self::add_to_product_index(&env, product_id, id);
        Self::add_to_verifier_pending(&env, &verifiers, id);
        Self::set_next_attestation_id(&env, id + 1);

        env.events().publish(
            (soroban_sdk::Symbol::new(&env, "attestation_submitted"),),
            (id, product_id, submitter, verifiers),
        );

        Ok(id)
    }

    pub fn approve_attestation(
        env: Env,
        verifier: Address,
        attestation_id: u64,
    ) -> Result<(), Error> {
        verifier.require_auth();

        let mut record = Self::load_attestation(&env, attestation_id)
            .ok_or(Error::AttestationNotFound)?;

        if record.status != AttestationStatus::Pending
            && record.status != AttestationStatus::Escalated
        {
            return Err(Error::AttestationNotPending);
        }

        if !Self::is_assigned_verifier(&record, &verifier) {
            return Err(Error::Unauthorized);
        }

        if Self::has_voted(&record, &verifier) {
            return Err(Error::AlreadyVoted);
        }

        let mut approvals = record.approvals.clone();
        approvals.push_back(verifier.clone());
        record.approvals = approvals;

        let required_quorum = if record.status == AttestationStatus::Escalated {
            crate::escalation::ESCALATED_QUORUM
        } else {
            ATTESTATION_QUORUM
        };

        let approval_count: u32 = record.approvals.len();
        if approval_count >= required_quorum {
            record.status = AttestationStatus::Approved;
            record.resolved_at = env.ledger().timestamp();
            Self::remove_from_verifier_pending(&env, &verifier, attestation_id);
            Self::sync_reputation_on_resolution(&env, &record, true);

            env.events().publish(
                (soroban_sdk::Symbol::new(&env, "attestation_approved"),),
                (attestation_id, verifier, approval_count),
            );
        }

        Self::save_attestation(&env, attestation_id, &record);
        Ok(())
    }

    pub fn reject_attestation(
        env: Env,
        verifier: Address,
        attestation_id: u64,
        reason: String,
    ) -> Result<(), Error> {
        verifier.require_auth();

        let mut record = Self::load_attestation(&env, attestation_id)
            .ok_or(Error::AttestationNotFound)?;

        if record.status != AttestationStatus::Pending
            && record.status != AttestationStatus::Escalated
        {
            return Err(Error::AttestationNotPending);
        }

        if !Self::is_assigned_verifier(&record, &verifier) {
            return Err(Error::Unauthorized);
        }

        if Self::has_voted(&record, &verifier) {
            return Err(Error::AlreadyVoted);
        }

        let mut rejections = record.rejections.clone();
        rejections.push_back(verifier.clone());
        record.rejections = rejections;

        record_dissent(&env, &mut record, verifier.clone(), reason.clone());

        let required_quorum = if record.status == AttestationStatus::Escalated {
            crate::escalation::ESCALATED_QUORUM
        } else {
            ATTESTATION_QUORUM
        };

        let rejection_count: u32 = record.rejections.len();
        if rejection_count >= required_quorum {
            record.status = AttestationStatus::Rejected;
            record.resolved_at = env.ledger().timestamp();
            Self::remove_from_verifier_pending(&env, &verifier, attestation_id);
            Self::sync_reputation_on_resolution(&env, &record, false);

            env.events().publish(
                (soroban_sdk::Symbol::new(&env, "attestation_rejected"),),
                (attestation_id, verifier, rejection_count),
            );
        }

        Self::save_attestation(&env, attestation_id, &record);
        Ok(())
    }

    pub fn escalate_attestation(
        env: Env,
        caller: Address,
        attestation_id: u64,
        additional_verifiers: Vec<Address>,
    ) -> Result<(), Error> {
        caller.require_auth();

        let mut record = Self::load_attestation(&env, attestation_id)
            .ok_or(Error::AttestationNotFound)?;

        if record.status != AttestationStatus::Pending {
            return Err(Error::AttestationNotPending);
        }

        if caller != record.submitter {
            return Err(Error::Unauthorized);
        }

        let expanded = escalate_verifiers(&env, &record.verifiers, &additional_verifiers);
        record.verifiers = expanded.clone();
        record.status = AttestationStatus::Escalated;

        Self::add_to_verifier_pending(&env, &additional_verifiers, attestation_id);
        Self::save_attestation(&env, attestation_id, &record);

        env.events().publish(
            (soroban_sdk::Symbol::new(&env, "attestation_escalated"),),
            (attestation_id, caller, expanded),
        );

        Ok(())
    }

    pub fn get_attestation(
        env: Env,
        attestation_id: u64,
    ) -> Result<AttestationRecord, Error> {
        Self::load_attestation(&env, attestation_id).ok_or(Error::AttestationNotFound)
    }

    pub fn get_attestations_for_product(
        env: Env,
        product_id: u64,
    ) -> Vec<AttestationRecord> {
        let ids = Self::product_attestation_ids(&env, product_id);
        let mut results = Vec::new(&env);
        for id in ids.iter() {
            if let Some(record) = Self::load_attestation(&env, id) {
                results.push_back(record);
            }
        }
        results
    }

    pub fn has_approved_attestation(env: Env, product_id: u64) -> bool {
        let ids = Self::product_attestation_ids(&env, product_id);
        for id in ids.iter() {
            if let Some(record) = Self::load_attestation(&env, id) {
                if record.status == AttestationStatus::Approved {
                    return true;
                }
            }
        }
        false
    }

    pub fn get_pending_for_verifier(
        env: Env,
        verifier: Address,
    ) -> Vec<AttestationRecord> {
        let ids = Self::verifier_pending_ids(&env, &verifier);
        let mut results = Vec::new(&env);
        for id in ids.iter() {
            if let Some(record) = Self::load_attestation(&env, id) {
                if record.status == AttestationStatus::Pending
                    || record.status == AttestationStatus::Escalated
                {
                    results.push_back(record);
                }
            }
        }
        results
    }
}

// Storage helpers
#[contractimpl]
impl AttestationContract {
    fn next_attestation_id(env: &Env) -> u64 {
        env.storage()
            .instance()
            .get(&"next_id")
            .unwrap_or(1u64)
    }

    fn set_next_attestation_id(env: &Env, id: u64) {
        env.storage().instance().set(&"next_id", &id);
    }

    fn load_attestation(env: &Env, id: u64) -> Option<AttestationRecord> {
        let key = (symbol_short!("att"), id);
        let item = env.storage().persistent().get(&key);
        if item.is_some() {
            env.storage().persistent().extend_ttl(
                &key,
                shared::constants::PERSISTENT_TTL_THRESHOLD,
                shared::constants::PERSISTENT_TTL_BUMP,
            );
        }
        item
    }

    fn save_attestation(env: &Env, id: u64, record: &AttestationRecord) {
        let key = (symbol_short!("att"), id);
        env.storage().persistent().set(&key, record);
        env.storage().persistent().extend_ttl(
            &key,
            shared::constants::PERSISTENT_TTL_THRESHOLD,
            shared::constants::PERSISTENT_TTL_BUMP,
        );
    }

    fn product_attestation_ids(env: &Env, product_id: u64) -> Vec<u64> {
        let key = (symbol_short!("p_atts"), product_id);
        let ids = env.storage().persistent().get(&key).unwrap_or(Vec::new(env));
        if !ids.is_empty() {
            env.storage().persistent().extend_ttl(
                &key,
                shared::constants::PERSISTENT_TTL_THRESHOLD,
                shared::constants::PERSISTENT_TTL_BUMP,
            );
        }
        ids
    }

    fn add_to_product_index(env: &Env, product_id: u64, attestation_id: u64) {
        let key = (symbol_short!("p_atts"), product_id);
        let mut ids = Self::product_attestation_ids(env, product_id);
        ids.push_back(attestation_id);
        env.storage().persistent().set(&key, &ids);
        env.storage().persistent().extend_ttl(
            &key,
            shared::constants::PERSISTENT_TTL_THRESHOLD,
            shared::constants::PERSISTENT_TTL_BUMP,
        );
    }

    fn verifier_pending_ids(env: &Env, verifier: &Address) -> Vec<u64> {
        let key = (symbol_short!("v_pend"), verifier.clone());
        let ids = env.storage().persistent().get(&key).unwrap_or(Vec::new(env));
        if !ids.is_empty() {
            env.storage().persistent().extend_ttl(
                &key,
                shared::constants::PERSISTENT_TTL_THRESHOLD,
                shared::constants::PERSISTENT_TTL_BUMP,
            );
        }
        ids
    }

    fn add_to_verifier_pending(env: &Env, verifiers: &Vec<Address>, attestation_id: u64) {
        for v in verifiers.iter() {
            let key = (symbol_short!("v_pend"), v.clone());
            let mut ids = Self::verifier_pending_ids(env, &v);
            ids.push_back(attestation_id);
            env.storage().persistent().set(&key, &ids);
            env.storage().persistent().extend_ttl(
                &key,
                shared::constants::PERSISTENT_TTL_THRESHOLD,
                shared::constants::PERSISTENT_TTL_BUMP,
            );
        }
    }

    fn remove_from_verifier_pending(env: &Env, verifier: &Address, attestation_id: u64) {
        let key = (symbol_short!("v_pend"), verifier.clone());
        let ids = Self::verifier_pending_ids(env, verifier);
        let mut filtered = Vec::new(env);
        for id in ids.iter() {
            if id != attestation_id {
                filtered.push_back(id);
            }
        }
        env.storage().persistent().set(&key, &filtered);
        env.storage().persistent().extend_ttl(
            &key,
            shared::constants::PERSISTENT_TTL_THRESHOLD,
            shared::constants::PERSISTENT_TTL_BUMP,
        );
    }

    fn is_assigned_verifier(record: &AttestationRecord, verifier: &Address) -> bool {
        for v in record.verifiers.iter() {
            if v == *verifier {
                return true;
            }
        }
        false
    }

    fn has_voted(record: &AttestationRecord, verifier: &Address) -> bool {
        for v in record.approvals.iter() {
            if v == *verifier {
                return true;
            }
        }
        for v in record.rejections.iter() {
            if v == *verifier {
                return true;
            }
        }
        false
    }

    fn sync_reputation_on_resolution(env: &Env, record: &AttestationRecord, approved: bool) {
        if let Some(v_registry) = env.storage().instance().get::<Symbol, Address>(&VERIFIER_REG_KEY) {
            let caller = env.current_contract_address();
            let fn_name = Symbol::new(env, "update_reputation_by_address");
            for v in record.approvals.iter() {
                let _: soroban_sdk::Val = env.invoke_contract(
                    &v_registry,
                    &fn_name,
                    svec![&env, caller.clone().into_val(env), v.into_val(env), approved.into_val(env)],
                );
            }
            for v in record.rejections.iter() {
                let _: soroban_sdk::Val = env.invoke_contract(
                    &v_registry,
                    &fn_name,
                    svec![&env, caller.clone().into_val(env), v.into_val(env), (!approved).into_val(env)],
                );
            }
        }
    }
}
