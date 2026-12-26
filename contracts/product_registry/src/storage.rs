use soroban_sdk::{symbol_short, Address, Env, Symbol, Vec};

use shared::constants::{PERSISTENT_TTL_BUMP, PERSISTENT_TTL_THRESHOLD};

use crate::types::Product;

const PROD_PREFIX: Symbol = symbol_short!("prod");
const OWNER_PREFIX: Symbol = symbol_short!("own_prod");

pub struct ProductsStore;

impl ProductsStore {
    pub fn product(env: &Env, id: u64) -> Option<Product> {
        let key = (PROD_PREFIX, id);
        let item = env.storage().persistent().get(&key);
        if item.is_some() {
            env.storage()
                .persistent()
                .extend_ttl(&key, PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_BUMP);
        }
        item
    }

    pub fn set_product(env: &Env, id: u64, product: &Product) {
        let key = (PROD_PREFIX, id);
        env.storage().persistent().set(&key, product);
        env.storage()
            .persistent()
            .extend_ttl(&key, PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_BUMP);
    }

    pub fn owner_product_ids(env: &Env, owner: &Address) -> Vec<u64> {
        let key = (OWNER_PREFIX, owner.clone());
        let ids = env.storage().persistent().get(&key).unwrap_or(Vec::new(env));
        if !ids.is_empty() {
            env.storage()
                .persistent()
                .extend_ttl(&key, PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_BUMP);
        }
        ids
    }

    pub fn add_to_owner(env: &Env, owner: &Address, product_id: u64) {
        let key = (OWNER_PREFIX, owner.clone());
        let mut ids = Self::owner_product_ids(env, owner);
        ids.push_back(product_id);
        env.storage().persistent().set(&key, &ids);
        env.storage()
            .persistent()
            .extend_ttl(&key, PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_BUMP);
    }

    pub fn remove_from_owner(env: &Env, owner: &Address, product_id: u64) {
        let key = (OWNER_PREFIX, owner.clone());
        let ids = Self::owner_product_ids(env, owner);
        let mut filtered = Vec::new(env);
        for id in ids.iter() {
            if id != product_id {
                filtered.push_back(id);
            }
        }
        env.storage().persistent().set(&key, &filtered);
        env.storage()
            .persistent()
            .extend_ttl(&key, PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_BUMP);
    }

    pub fn next_product_id(env: &Env) -> u64 {
        env.storage().instance().get(&"next_id").unwrap_or(1u64)
    }

    pub fn set_next_product_id(env: &Env, id: u64) {
        env.storage().instance().set(&"next_id", &id);
    }

    pub fn total_products(env: &Env) -> u64 {
        env.storage().instance().get(&"total").unwrap_or(0u64)
    }

    pub fn set_total_products(env: &Env, total: u64) {
        env.storage().instance().set(&"total", &total);
    }
}
