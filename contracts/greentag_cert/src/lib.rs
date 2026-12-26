#![no_std]

pub mod templates;
pub mod types;
pub mod verification;

use soroban_sdk::{contract, contractimpl, symbol_short, vec as svec, Address, Env, IntoVal, String, Symbol, Vec};

use shared::auth::{
    check_product_active, init_admin, require_stored_admin,
    transfer_admin as transfer_stored_admin,
};
use shared::errors::Error;
use shared::types::CertType;

use crate::types::CertificateRecord;

const PRODUCT_REG_KEY: Symbol = symbol_short!("prod_reg");
const ATTESTATION_KEY: Symbol = symbol_short!("att_ctr");

#[contract]
pub struct GreenTagCertContract;

#[contractimpl]
impl GreenTagCertContract {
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

    pub fn set_attestation_contract(
        env: Env,
        admin: Address,
        attestation: Address,
    ) -> Result<(), Error> {
        require_stored_admin(&env, &admin)?;
        env.storage().instance().set(&ATTESTATION_KEY, &attestation);
        Ok(())
    }

    pub fn issue_certificate(
        env: Env,
        issuer: Address,
        product_id: u64,
        cert_type: CertType,
        holder: Address,
        expires_at: u64,
        metadata_ipfs_hash: String,
    ) -> Result<u64, Error> {
        issuer.require_auth();

        if metadata_ipfs_hash.is_empty() {
            return Err(Error::InvalidCertificateData);
        }
        if expires_at != 0 && expires_at <= env.ledger().timestamp() {
            return Err(Error::InvalidCertificateData);
        }

        if let Some(registry) = env.storage().instance().get::<Symbol, Address>(&PRODUCT_REG_KEY) {
            check_product_active(&env, &registry, product_id)?;
        }

        if let Some(att_ctr) = env.storage().instance().get::<Symbol, Address>(&ATTESTATION_KEY) {
            let approved: bool = env.invoke_contract(
                &att_ctr,
                &Symbol::new(&env, "has_approved_attestation"),
                svec![&env, product_id.into_val(&env)],
            );
            if !approved {
                return Err(Error::QuorumNotReached);
            }
        }

        let id = Self::next_certificate_id(&env);

        let record = CertificateRecord {
            id,
            product_id,
            cert_type: cert_type.clone(),
            issuer: issuer.clone(),
            holder: holder.clone(),
            issued_at: env.ledger().timestamp(),
            expires_at,
            revoked_at: 0,
            metadata_ipfs_hash: metadata_ipfs_hash.clone(),
            is_revoked: false,
            revocation_reason: String::from_str(&env, ""),
        };

        Self::save_certificate(&env, id, &record);
        Self::add_to_product_index(&env, product_id, id);
        Self::add_to_issuer_index(&env, &issuer, id);
        Self::set_next_certificate_id(&env, id + 1);

        env.events().publish(
            (soroban_sdk::Symbol::new(&env, "certificate_issued"),),
            (id, product_id, issuer, cert_type, holder),
        );

        Ok(id)
    }

    pub fn verify_certificate(env: Env, certificate_id: u64) -> Result<bool, Error> {
        let record = Self::load_certificate(&env, certificate_id)
            .ok_or(Error::CertificateNotFound)?;

        if record.is_revoked {
            return Ok(false);
        }

        if record.expires_at != 0 && env.ledger().timestamp() > record.expires_at {
            return Ok(false);
        }

        Ok(true)
    }

    pub fn revoke_certificate(
        env: Env,
        caller: Address,
        certificate_id: u64,
        reason: String,
    ) -> Result<(), Error> {
        caller.require_auth();

        let mut record = Self::load_certificate(&env, certificate_id)
            .ok_or(Error::CertificateNotFound)?;

        if caller != record.issuer {
            return Err(Error::Unauthorized);
        }

        if record.is_revoked {
            return Err(Error::CertificateAlreadyRevoked);
        }

        record.is_revoked = true;
        record.revoked_at = env.ledger().timestamp();
        record.revocation_reason = reason.clone();

        Self::save_certificate(&env, certificate_id, &record);

        env.events().publish(
            (soroban_sdk::Symbol::new(&env, "certificate_revoked"),),
            (certificate_id, caller, reason),
        );

        Ok(())
    }

    pub fn get_certificate(
        env: Env,
        certificate_id: u64,
    ) -> Result<CertificateRecord, Error> {
        Self::load_certificate(&env, certificate_id).ok_or(Error::CertificateNotFound)
    }

    pub fn get_certificates_for_product(
        env: Env,
        product_id: u64,
    ) -> Vec<CertificateRecord> {
        let ids = Self::product_certificate_ids(&env, product_id);
        let mut results = Vec::new(&env);
        for id in ids.iter() {
            if let Some(record) = Self::load_certificate(&env, id) {
                results.push_back(record);
            }
        }
        results
    }

    pub fn get_certificates_by_issuer(
        env: Env,
        issuer: Address,
    ) -> Vec<CertificateRecord> {
        let ids = Self::issuer_certificate_ids(&env, &issuer);
        let mut results = Vec::new(&env);
        for id in ids.iter() {
            if let Some(record) = Self::load_certificate(&env, id) {
                results.push_back(record);
            }
        }
        results
    }
}

// Storage helpers
#[contractimpl]
impl GreenTagCertContract {
    fn next_certificate_id(env: &Env) -> u64 {
        env.storage()
            .instance()
            .get(&"next_id")
            .unwrap_or(1u64)
    }

    fn set_next_certificate_id(env: &Env, id: u64) {
        env.storage().instance().set(&"next_id", &id);
    }

    fn load_certificate(env: &Env, id: u64) -> Option<CertificateRecord> {
        let key = (symbol_short!("cert"), id);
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

    fn save_certificate(env: &Env, id: u64, record: &CertificateRecord) {
        let key = (symbol_short!("cert"), id);
        env.storage().persistent().set(&key, record);
        env.storage().persistent().extend_ttl(
            &key,
            shared::constants::PERSISTENT_TTL_THRESHOLD,
            shared::constants::PERSISTENT_TTL_BUMP,
        );
    }

    fn product_certificate_ids(env: &Env, product_id: u64) -> Vec<u64> {
        let key = (symbol_short!("p_certs"), product_id);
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

    fn add_to_product_index(env: &Env, product_id: u64, cert_id: u64) {
        let key = (symbol_short!("p_certs"), product_id);
        let mut ids = Self::product_certificate_ids(env, product_id);
        ids.push_back(cert_id);
        env.storage().persistent().set(&key, &ids);
        env.storage().persistent().extend_ttl(
            &key,
            shared::constants::PERSISTENT_TTL_THRESHOLD,
            shared::constants::PERSISTENT_TTL_BUMP,
        );
    }

    fn issuer_certificate_ids(env: &Env, issuer: &Address) -> Vec<u64> {
        let key = (symbol_short!("i_certs"), issuer.clone());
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

    fn add_to_issuer_index(env: &Env, issuer: &Address, cert_id: u64) {
        let key = (symbol_short!("i_certs"), issuer.clone());
        let mut ids = Self::issuer_certificate_ids(env, issuer);
        ids.push_back(cert_id);
        env.storage().persistent().set(&key, &ids);
        env.storage().persistent().extend_ttl(
            &key,
            shared::constants::PERSISTENT_TTL_THRESHOLD,
            shared::constants::PERSISTENT_TTL_BUMP,
        );
    }
}
