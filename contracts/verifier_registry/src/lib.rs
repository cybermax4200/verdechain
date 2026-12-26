#![no_std]

pub mod insurance;
pub mod reputation;
pub mod staking;
pub mod types;

use soroban_sdk::{contract, contractimpl, symbol_short, Address, Env, String, Symbol, Vec};

use shared::auth::{
    get_admin as get_stored_admin, init_admin, require_stored_admin,
    transfer_admin as transfer_stored_admin,
};
use shared::errors::Error;

const ATTESTATION_CONTRACT_KEY: Symbol = symbol_short!("att_ctr");
const STAKE_TOKEN_KEY: Symbol = symbol_short!("stk_tok");

use crate::staking::{
    add_stake, complete_stake_withdrawal, get_all_verifiers, get_stake, get_verifier_by_address,
    get_verifier_record, register_verifier, request_stake_withdrawal, update_last_active,
};
use crate::types::{InsurancePool, ReputationScore, StakeRecord, VerifierRecord};

#[contract]
pub struct VerifierRegistryContract;

#[contractimpl]
impl VerifierRegistryContract {
    pub fn initialize(env: Env, admin: Address, stake_token: Address) -> Result<(), Error> {
        init_admin(&env, &admin)?;
        env.storage().instance().set(&STAKE_TOKEN_KEY, &stake_token);
        Ok(())
    }

    pub fn get_admin(env: Env) -> Result<Address, Error> {
        get_stored_admin(&env)
    }

    pub fn transfer_admin(env: Env, admin: Address, new_admin: Address) -> Result<(), Error> {
        transfer_stored_admin(&env, &admin, &new_admin)
    }

    pub fn get_stake_token(env: Env) -> Result<Address, Error> {
        env.storage()
            .instance()
            .get(&STAKE_TOKEN_KEY)
            .ok_or(Error::NotFound)
    }

    pub fn set_attestation_contract(
        env: Env,
        admin: Address,
        attestation_contract: Address,
    ) -> Result<(), Error> {
        require_stored_admin(&env, &admin)?;
        env.storage()
            .instance()
            .set(&ATTESTATION_CONTRACT_KEY, &attestation_contract);
        Ok(())
    }

    pub fn register_verifier(
        env: Env,
        verifier: Address,
        admin: Address,
        name: String,
        initial_stake: i128,
    ) -> Result<u64, Error> {
        verifier.require_auth();
        register_verifier(&env, &verifier, &admin, name, initial_stake)
    }

    pub fn add_stake(env: Env, verifier: Address, amount: i128) -> Result<(), Error> {
        verifier.require_auth();
        add_stake(&env, &verifier, amount)
    }

    pub fn request_stake_withdrawal(
        env: Env,
        verifier: Address,
        amount: i128,
    ) -> Result<(), Error> {
        verifier.require_auth();
        request_stake_withdrawal(&env, &verifier, amount)
    }

    pub fn complete_stake_withdrawal(env: Env, verifier: Address) -> Result<i128, Error> {
        verifier.require_auth();
        complete_stake_withdrawal(&env, &verifier)
    }

    pub fn get_verifier(env: Env, verifier_id: u64) -> Result<VerifierRecord, Error> {
        get_verifier_record(&env, verifier_id)
    }

    pub fn get_verifier_by_address(env: Env, address: Address) -> Result<VerifierRecord, Error> {
        get_verifier_by_address(&env, &address)
    }

    pub fn is_verifier_active(env: Env, address: Address) -> bool {
        match get_verifier_by_address(&env, &address) {
            Ok(record) => record.status == shared::types::VerifierStatus::Active,
            Err(_) => false,
        }
    }

    pub fn get_verifier_stake(env: Env, verifier_id: u64) -> StakeRecord {
        get_stake(&env, verifier_id)
    }

    pub fn get_all_verifiers(env: Env) -> Vec<VerifierRecord> {
        get_all_verifiers(&env)
    }

    pub fn get_reputation(env: Env, verifier_id: u64) -> Result<ReputationScore, Error> {
        reputation::get_or_compute_reputation(&env, verifier_id)
    }

    pub fn update_reputation(
        env: Env,
        caller: Address,
        verifier_id: u64,
        attestation_successful: bool,
    ) -> Result<ReputationScore, Error> {
        require_admin_or_attestation(&env, &caller)?;
        reputation::update_reputation(&env, verifier_id, attestation_successful)
    }

    pub fn update_reputation_by_address(
        env: Env,
        caller: Address,
        verifier: Address,
        attestation_successful: bool,
    ) -> Result<ReputationScore, Error> {
        require_admin_or_attestation(&env, &caller)?;
        let verifier_id = staking::resolve_verifier_id(&env, &verifier)?;
        reputation::update_reputation(&env, verifier_id, attestation_successful)
    }

    pub fn get_verifier_rankings(env: Env) -> Vec<ReputationScore> {
        reputation::get_verifier_rankings(&env)
    }

    pub fn suspend_verifier(
        env: Env,
        admin: Address,
        verifier_id: u64,
    ) -> Result<(), Error> {
        require_stored_admin(&env, &admin)?;
        staking::suspend_verifier(&env, verifier_id)
    }

    pub fn reactivate_verifier(
        env: Env,
        admin: Address,
        verifier_id: u64,
    ) -> Result<(), Error> {
        require_stored_admin(&env, &admin)?;
        staking::reactivate_verifier(&env, verifier_id)
    }

    pub fn slash_verifier(
        env: Env,
        admin: Address,
        verifier_id: u64,
        amount: i128,
    ) -> Result<(), Error> {
        require_stored_admin(&env, &admin)?;
        staking::slash_verifier(&env, verifier_id, amount)
    }

    pub fn heartbeat(env: Env, verifier: Address) -> Result<(), Error> {
        verifier.require_auth();
        let id = staking::resolve_verifier_id(&env, &verifier)?;
        update_last_active(&env, id)
    }

    pub fn get_insurance_pool(env: Env) -> InsurancePool {
        insurance::get_pool_details(&env)
    }

    pub fn claim_insurance(
        env: Env,
        admin: Address,
        recipient: Address,
        amount: i128,
    ) -> Result<(), Error> {
        require_stored_admin(&env, &admin)?;
        if amount <= 0 {
            return Err(Error::InvalidInput);
        }
        if !insurance::claim_from_pool(&env, amount) {
            return Err(Error::InsufficientStake);
        }
        let token_addr: Address = env
            .storage()
            .instance()
            .get(&STAKE_TOKEN_KEY)
            .ok_or(Error::NotFound)?;
        soroban_sdk::token::Client::new(&env, &token_addr).transfer(
            &env.current_contract_address(),
            &recipient,
            &amount,
        );
        Ok(())
    }
}

fn require_admin_or_attestation(env: &Env, caller: &Address) -> Result<(), Error> {
    let admin = get_stored_admin(env)?;
    let is_attestation = env
        .storage()
        .instance()
        .get::<Symbol, Address>(&ATTESTATION_CONTRACT_KEY)
        .map(|addr| addr == *caller)
        .unwrap_or(false);

    if *caller != admin && !is_attestation {
        return Err(Error::Unauthorized);
    }
    caller.require_auth();
    Ok(())
}
