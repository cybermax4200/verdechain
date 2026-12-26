#![cfg(test)]

use soroban_sdk::{
    testutils::{Address as _, Ledger},
    Address, Env, String,
};

use verifier_registry::VerifierRegistryContract;
use verifier_registry::VerifierRegistryContractClient;
use shared::errors::Error;

fn setup_with_verifier() -> (Env, VerifierRegistryContractClient<'static>, u64, Address, Address) {
    let env = Env::default();
    env.mock_all_auths();

    let verifier = Address::generate(&env);
    let admin = Address::generate(&env);
    let token_admin = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(token_admin);
    let token_id = sac.address();
    let token_admin_client = soroban_sdk::token::StellarAssetClient::new(&env, &token_id);
    token_admin_client.mint(&verifier, &100_000_000_000);

    let contract_id = env.register_contract(None, VerifierRegistryContract);
    let client = VerifierRegistryContractClient::new(&env, &contract_id);
    client.initialize(&admin, &token_id);

    let name = String::from_str(&env, "Reputable Verifier");
    let stake: i128 = 10_000_000_000;

    let id = client.register_verifier(&verifier, &admin, &name, &stake);

    (env, client, id, verifier, admin)
}

#[test]
fn test_initial_reputation_is_zero() {
    let (_, client, id, _verifier, _admin) = setup_with_verifier();

    let score = client.get_reputation(&id);
    assert_eq!(score.overall_score, 0);
    assert_eq!(score.total_attestations, 0);
}

#[test]
fn test_reputation_increases_with_successful_attestations() {
    let (_env, client, id, _verifier, admin) = setup_with_verifier();

    let score1 = client.update_reputation(&admin, &id, &true);
    assert_eq!(score1.total_attestations, 1);
    assert_eq!(score1.successful_attestations, 1);
    assert!(score1.overall_score > 0);

    let score2 = client.update_reputation(&admin, &id, &true);
    assert_eq!(score2.total_attestations, 2);
    assert_eq!(score2.successful_attestations, 2);

    assert!(score2.overall_score >= score1.overall_score);
}

#[test]
fn test_reputation_with_mixed_results() {
    let (_env, client, id, _verifier, admin) = setup_with_verifier();

    for _ in 0..8 {
        client.update_reputation(&admin, &id, &true);
    }

    let score_after_good = client.get_reputation(&id);
    assert_eq!(score_after_good.total_attestations, 8);
    assert_eq!(score_after_good.successful_attestations, 8);

    client.update_reputation(&admin, &id, &false);
    client.update_reputation(&admin, &id, &false);

    let score_after_mixed = client.get_reputation(&id);
    assert_eq!(score_after_mixed.total_attestations, 10);
    assert_eq!(score_after_mixed.successful_attestations, 8);
    assert_eq!(score_after_mixed.failed_attestations, 2);
    assert_eq!(score_after_mixed.accuracy_score, 80);
}

#[test]
fn test_verifier_rankings() {
    let (env, _client, _id, _verifier, admin) = setup_with_verifier();

    let verifier2 = Address::generate(&env);
    let admin2 = Address::generate(&env);
    let token_admin = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(token_admin);
    let token_id = sac.address();
    let token_admin_client = soroban_sdk::token::StellarAssetClient::new(&env, &token_id);
    token_admin_client.mint(&_verifier, &100_000_000_000);
    token_admin_client.mint(&verifier2, &100_000_000_000);

    let contract_id = env.register_contract(None, VerifierRegistryContract);
    let client = VerifierRegistryContractClient::new(&env, &contract_id);
    client.initialize(&admin, &token_id);

    let id1 = client.register_verifier(
        &_verifier,
        &_verifier,
        &String::from_str(&env, "First"),
        &10_000_000_000,
    );
    let id2 = client.register_verifier(
        &verifier2,
        &admin2,
        &String::from_str(&env, "Second"),
        &10_000_000_000,
    );

    client.update_reputation(&admin, &id1, &true);
    client.update_reputation(&admin, &id1, &true);

    client.update_reputation(&admin, &id2, &true);
    client.update_reputation(&admin, &id2, &false);

    let rankings = client.get_verifier_rankings();
    assert_eq!(rankings.len(), 2);
}

#[test]
fn test_reputation_has_correct_weights() {
    let (env, client, id, _verifier, _admin) = setup_with_verifier();

    env.ledger().set_timestamp(31_536_000);

    let score = client.get_reputation(&id);
    assert_eq!(score.longevity_score, 100);
}

#[test]
fn test_unauthorized_admin_actions_fail() {
    let (env, client, id, _verifier, _admin) = setup_with_verifier();
    let attacker = Address::generate(&env);

    assert_eq!(
        client.try_update_reputation(&attacker, &id, &true).err().unwrap(),
        Ok(Error::Unauthorized)
    );
    assert_eq!(
        client.try_suspend_verifier(&attacker, &id).err().unwrap(),
        Ok(Error::Unauthorized)
    );
    assert_eq!(
        client.try_slash_verifier(&attacker, &id, &1_000_000).err().unwrap(),
        Ok(Error::Unauthorized)
    );
}
