use soroban_sdk::{symbol_short, Address, Env, Map, Symbol, Vec};

use shared::constants::{
    INSTANCE_TTL_BUMP, INSTANCE_TTL_THRESHOLD, PERSISTENT_TTL_BUMP, PERSISTENT_TTL_THRESHOLD,
};

use crate::types::{LifecycleEvent, LifecycleStage, MilestoneConfig};

const EVENT_PREFIX: Symbol = symbol_short!("evt");
const PROD_EVENTS_PREFIX: Symbol = symbol_short!("p_evts");

pub struct LifecycleStore;

impl LifecycleStore {
    pub fn event(env: &Env, product_id: u64, event_id: u64) -> Option<LifecycleEvent> {
        let key = (EVENT_PREFIX, product_id, event_id);
        let item = env.storage().persistent().get(&key);
        if item.is_some() {
            env.storage()
                .persistent()
                .extend_ttl(&key, PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_BUMP);
        }
        item
    }

    pub fn set_event(env: &Env, product_id: u64, event: &LifecycleEvent) {
        let key = (EVENT_PREFIX, product_id, event.id);
        env.storage().persistent().set(&key, event);
        env.storage()
            .persistent()
            .extend_ttl(&key, PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_BUMP);
    }

    pub fn product_event_ids(env: &Env, product_id: u64) -> Vec<u64> {
        let key = (PROD_EVENTS_PREFIX, product_id);
        let ids = env.storage().persistent().get(&key).unwrap_or(Vec::new(env));
        if !ids.is_empty() {
            env.storage()
                .persistent()
                .extend_ttl(&key, PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_BUMP);
        }
        ids
    }

    pub fn add_event_id(env: &Env, product_id: u64, event_id: u64) {
        let key = (PROD_EVENTS_PREFIX, product_id);
        let mut ids = Self::product_event_ids(env, product_id);
        ids.push_back(event_id);
        env.storage().persistent().set(&key, &ids);
        env.storage()
            .persistent()
            .extend_ttl(&key, PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_BUMP);
    }

    pub fn next_event_id(env: &Env) -> u64 {
        env.storage().instance().get(&"next_event_id").unwrap_or(1u64)
    }

    pub fn set_next_event_id(env: &Env, id: u64) {
        env.storage().instance().set(&"next_event_id", &id);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_TTL_THRESHOLD, INSTANCE_TTL_BUMP);
    }

    pub fn milestone_configs(env: &Env) -> Map<LifecycleStage, MilestoneConfig> {
        env.storage()
            .instance()
            .get(&"milestone_configs")
            .unwrap_or(Map::new(env))
    }

    pub fn set_milestone_configs(env: &Env, configs: &Map<LifecycleStage, MilestoneConfig>) {
        env.storage().instance().set(&"milestone_configs", configs);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_TTL_THRESHOLD, INSTANCE_TTL_BUMP);
    }

    pub fn carbon_oracle(env: &Env) -> Option<Address> {
        env.storage().instance().get(&"carbon_oracle")
    }

    pub fn set_carbon_oracle(env: &Env, address: &Address) {
        env.storage().instance().set(&"carbon_oracle", address);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_TTL_THRESHOLD, INSTANCE_TTL_BUMP);
    }

    pub fn product_registry(env: &Env) -> Option<Address> {
        env.storage().instance().get(&"product_registry")
    }

    pub fn set_product_registry(env: &Env, address: &Address) {
        env.storage().instance().set(&"product_registry", address);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_TTL_THRESHOLD, INSTANCE_TTL_BUMP);
    }

    pub fn events_for_product(env: &Env, product_id: u64) -> Vec<LifecycleEvent> {
        let ids = Self::product_event_ids(env, product_id);
        let mut result = Vec::new(env);
        for id in ids.iter() {
            if let Some(event) = Self::event(env, product_id, id) {
                result.push_back(event);
            }
        }
        result
    }
}
