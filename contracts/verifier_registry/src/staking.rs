use soroban_sdk::{symbol_short, token, Address, Env, Symbol};

use shared::constants::{
    INSTANCE_TTL_BUMP, INSTANCE_TTL_THRESHOLD, MIN_STAKE, PERSISTENT_TTL_BUMP,
    PERSISTENT_TTL_THRESHOLD, STAKE_LOCK_PERIOD,
};
use shared::errors::Error;
use shared::types::VerifierStatus;

use crate::insurance;
use crate::types::{StakeRecord, VerifierRecord};

const STAKE_TOKEN_KEY: Symbol = symbol_short!("stk_tok");
const VERIFIER_PREFIX: Symbol = symbol_short!("ver");
const STAKE_PREFIX: Symbol = symbol_short!("stk");
const ADDR_PREFIX: Symbol = symbol_short!("v_addr");

fn transfer_stake_in(env: &Env, from: &Address, amount: i128) -> Result<(), Error> {
    if let Some(token_addr) = env.storage().instance().get::<Symbol, Address>(&STAKE_TOKEN_KEY) {
        token::Client::new(env, &token_addr).transfer(from, &env.current_contract_address(), &amount);
    }
    Ok(())
}

fn transfer_stake_out(env: &Env, to: &Address, amount: i128) -> Result<(), Error> {
    if amount > 0 {
        if let Some(token_addr) = env.storage().instance().get::<Symbol, Address>(&STAKE_TOKEN_KEY) {
            token::Client::new(env, &token_addr).transfer(&env.current_contract_address(), to, &amount);
        }
    }
    Ok(())
}

pub fn register_verifier(
    env: &Env,
    verifier: &Address,
    admin: &Address,
    name: soroban_sdk::String,
    initial_stake: i128,
) -> Result<u64, Error> {
    if initial_stake < MIN_STAKE {
        return Err(Error::InsufficientStake);
    }

    if name.is_empty() {
        return Err(Error::InvalidInput);
    }

    if env.storage().persistent().has(&(ADDR_PREFIX, verifier.clone())) {
        return Err(Error::VerifierAlreadyRegistered);
    }

    transfer_stake_in(env, verifier, initial_stake)?;

    let id = next_verifier_id(env);
    let record = VerifierRecord {
        id,
        verifier: verifier.clone(),
        admin: admin.clone(),
        name: name.clone(),
        status: VerifierStatus::Active,
        registered_at: env.ledger().timestamp(),
        last_active: env.ledger().timestamp(),
    };

    let stake = StakeRecord {
        amount: initial_stake,
        locked_until: 0,
        withdrawal_requested_at: 0,
        cooldown_start: 0,
    };

    set_verifier(env, id, &record);
    set_stake(env, id, &stake);
    set_verifier_id_by_address(env, verifier, id);
    set_next_verifier_id(env, id + 1);

    env.events().publish(
        (soroban_sdk::Symbol::new(env, "verifier_registered"),),
        (id, verifier.clone(), name, initial_stake),
    );

    Ok(id)
}

pub fn add_stake(env: &Env, verifier: &Address, amount: i128) -> Result<(), Error> {
    if amount <= 0 {
        return Err(Error::InvalidInput);
    }

    let id = resolve_verifier_id(env, verifier)?;
    let record = get_verifier_record(env, id)?;

    if record.status != VerifierStatus::Active && record.status != VerifierStatus::Inactive {
        return Err(Error::VerifierNotActive);
    }

    transfer_stake_in(env, verifier, amount)?;

    let mut stake = get_stake(env, id);
    stake.amount += amount;
    set_stake(env, id, &stake);

    if record.status == VerifierStatus::Inactive {
        let mut updated = record;
        updated.status = VerifierStatus::Active;
        updated.last_active = env.ledger().timestamp();
        set_verifier(env, id, &updated);
    }

    env.events().publish(
        (soroban_sdk::Symbol::new(env, "stake_added"),),
        (id, verifier.clone(), amount, stake.amount),
    );

    Ok(())
}

pub fn request_stake_withdrawal(
    env: &Env,
    verifier: &Address,
    amount: i128,
) -> Result<(), Error> {
    if amount <= 0 {
        return Err(Error::InvalidInput);
    }

    let id = resolve_verifier_id(env, verifier)?;
    let mut stake = load_stake(env, id).ok_or(Error::VerifierNotFound)?;

    if stake.amount < amount {
        return Err(Error::InsufficientStake);
    }

    if stake.amount - amount < MIN_STAKE {
        return Err(Error::InsufficientStake);
    }

    if stake.withdrawal_requested_at != 0 {
        return Err(Error::StakeLocked);
    }

    stake.withdrawal_requested_at = env.ledger().timestamp();
    stake.cooldown_start = env.ledger().timestamp();
    set_stake(env, id, &stake);

    env.events().publish(
        (soroban_sdk::Symbol::new(env, "withdrawal_requested"),),
        (id, verifier.clone(), amount),
    );

    Ok(())
}

pub fn complete_stake_withdrawal(env: &Env, verifier: &Address) -> Result<i128, Error> {
    let id = resolve_verifier_id(env, verifier)?;
    let mut stake = load_stake(env, id).ok_or(Error::VerifierNotFound)?;

    if stake.withdrawal_requested_at == 0 {
        return Err(Error::StakeLocked);
    }

    let now = env.ledger().timestamp();
    if now < stake.cooldown_start + STAKE_LOCK_PERIOD {
        return Err(Error::StakeLocked);
    }

    let excess = stake.amount - MIN_STAKE;
    stake.amount = MIN_STAKE;
    stake.withdrawal_requested_at = 0;
    stake.cooldown_start = 0;
    set_stake(env, id, &stake);

    transfer_stake_out(env, verifier, excess)?;

    env.events().publish(
        (soroban_sdk::Symbol::new(env, "withdrawal_completed"),),
        (id, verifier.clone(), excess),
    );

    Ok(excess)
}

pub fn get_stake(env: &Env, verifier_id: u64) -> StakeRecord {
    load_stake(env, verifier_id).unwrap_or(StakeRecord {
        amount: 0,
        locked_until: 0,
        withdrawal_requested_at: 0,
        cooldown_start: 0,
    })
}

pub fn get_verifier_record(env: &Env, id: u64) -> Result<VerifierRecord, Error> {
    load_verifier(env, id).ok_or(Error::VerifierNotFound)
}

pub fn get_verifier_by_address(env: &Env, address: &Address) -> Result<VerifierRecord, Error> {
    let id = resolve_verifier_id(env, address)?;
    get_verifier_record(env, id)
}

pub fn get_all_verifiers(env: &Env) -> soroban_sdk::Vec<VerifierRecord> {
    let mut result = soroban_sdk::Vec::new(env);
    let max_id = next_verifier_id(env);
    for id in 1..max_id {
        if let Some(record) = load_verifier(env, id) {
            result.push_back(record);
        }
    }
    result
}

pub fn update_last_active(env: &Env, verifier_id: u64) -> Result<(), Error> {
    let mut record = load_verifier(env, verifier_id).ok_or(Error::VerifierNotFound)?;
    record.last_active = env.ledger().timestamp();
    set_verifier(env, verifier_id, &record);
    Ok(())
}

pub fn suspend_verifier(env: &Env, verifier_id: u64) -> Result<(), Error> {
    let mut record = load_verifier(env, verifier_id).ok_or(Error::VerifierNotFound)?;
    record.status = VerifierStatus::Suspended;
    set_verifier(env, verifier_id, &record);

    env.events().publish(
        (soroban_sdk::Symbol::new(env, "verifier_suspended"),),
        (verifier_id,),
    );

    Ok(())
}

pub fn reactivate_verifier(env: &Env, verifier_id: u64) -> Result<(), Error> {
    let mut record = load_verifier(env, verifier_id).ok_or(Error::VerifierNotFound)?;
    let stake = get_stake(env, verifier_id);
    if stake.amount < MIN_STAKE {
        return Err(Error::InsufficientStake);
    }
    record.status = VerifierStatus::Active;
    record.last_active = env.ledger().timestamp();
    set_verifier(env, verifier_id, &record);

    env.events().publish(
        (soroban_sdk::Symbol::new(env, "verifier_reactivated"),),
        (verifier_id,),
    );

    Ok(())
}

pub fn slash_verifier(env: &Env, verifier_id: u64, amount: i128) -> Result<(), Error> {
    let mut record = load_verifier(env, verifier_id).ok_or(Error::VerifierNotFound)?;
    record.status = VerifierStatus::Slashed;
    set_verifier(env, verifier_id, &record);

    let mut stake = get_stake(env, verifier_id);
    if amount > 0 && amount <= stake.amount {
        stake.amount -= amount;
        set_stake(env, verifier_id, &stake);
        insurance::contribute_to_pool(env, amount);
    }

    env.events().publish(
        (soroban_sdk::Symbol::new(env, "verifier_slashed"),),
        (verifier_id, amount),
    );

    Ok(())
}

pub fn resolve_verifier_id(env: &Env, address: &Address) -> Result<u64, Error> {
    let key = (ADDR_PREFIX, address.clone());
    let id = env.storage().persistent().get(&key).ok_or(Error::VerifierNotFound)?;
    env.storage()
        .persistent()
        .extend_ttl(&key, PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_BUMP);
    Ok(id)
}

// --- Storage helpers ---

pub fn next_verifier_id(env: &Env) -> u64 {
    env.storage()
        .instance()
        .get(&"next_verifier_id")
        .unwrap_or(1u64)
}

fn set_next_verifier_id(env: &Env, id: u64) {
    env.storage().instance().set(&"next_verifier_id", &id);
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_TTL_THRESHOLD, INSTANCE_TTL_BUMP);
}

fn load_verifier(env: &Env, id: u64) -> Option<VerifierRecord> {
    let key = (VERIFIER_PREFIX, id);
    let item = env.storage().persistent().get(&key);
    if item.is_some() {
        env.storage()
            .persistent()
            .extend_ttl(&key, PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_BUMP);
    }
    item
}

fn set_verifier(env: &Env, id: u64, record: &VerifierRecord) {
    let key = (VERIFIER_PREFIX, id);
    env.storage().persistent().set(&key, record);
    env.storage()
        .persistent()
        .extend_ttl(&key, PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_BUMP);
}

fn load_stake(env: &Env, id: u64) -> Option<StakeRecord> {
    let key = (STAKE_PREFIX, id);
    let item = env.storage().persistent().get(&key);
    if item.is_some() {
        env.storage()
            .persistent()
            .extend_ttl(&key, PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_BUMP);
    }
    item
}

fn set_stake(env: &Env, id: u64, stake: &StakeRecord) {
    let key = (STAKE_PREFIX, id);
    env.storage().persistent().set(&key, stake);
    env.storage()
        .persistent()
        .extend_ttl(&key, PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_BUMP);
}

fn set_verifier_id_by_address(env: &Env, address: &Address, id: u64) {
    let key = (ADDR_PREFIX, address.clone());
    env.storage().persistent().set(&key, &id);
    env.storage()
        .persistent()
        .extend_ttl(&key, PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_BUMP);
}
