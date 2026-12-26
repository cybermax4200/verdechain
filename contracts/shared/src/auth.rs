use soroban_sdk::{symbol_short, Address, Env, Symbol};

use crate::errors::Error;

const ADMIN_KEY: Symbol = symbol_short!("admin");

/// Initializes the contract's single admin address once.
pub fn init_admin(env: &Env, admin: &Address) -> Result<(), Error> {
    if env.storage().instance().has(&ADMIN_KEY) {
        return Err(Error::AlreadyExists);
    }
    admin.require_auth();
    env.storage().instance().set(&ADMIN_KEY, admin);
    Ok(())
}

/// Returns the stored admin address or `Error::Unauthorized` if uninitialized.
pub fn get_admin(env: &Env) -> Result<Address, Error> {
    env.storage()
        .instance()
        .get(&ADMIN_KEY)
        .ok_or(Error::Unauthorized)
}

/// Verifies that `caller` matches the stored admin and has authorized the call.
pub fn require_stored_admin(env: &Env, caller: &Address) -> Result<(), Error> {
    let admin = get_admin(env)?;
    if admin != *caller {
        return Err(Error::Unauthorized);
    }
    caller.require_auth();
    Ok(())
}

pub fn require_admin(env: &Env, admin: &Address) {
    if env.current_contract_address() != *admin {
        panic_if_not_admin(admin);
    }
}

fn panic_if_not_admin(admin: &Address) {
    admin.require_auth();
}

pub fn require_owner(_env: &Env, owner: &Address) {
    owner.require_auth();
}

pub fn check_owner(owner: &Address) -> Result<(), Error> {
    owner.require_auth();
    Ok(())
}

pub fn check_admin(admin: &Address, caller: &Address) -> Result<(), Error> {
    if admin != caller {
        return Err(Error::Unauthorized);
    }
    caller.require_auth();
    Ok(())
}
