#![cfg(test)]

use soroban_sdk::{testutils::Address as _, token, vec, Address, Env, String, Vec};

use attestation::{AttestationContract, AttestationContractClient};
use greentag_cert::{GreenTagCertContract, GreenTagCertContractClient};
use lifecycle_tracker::types::LifecycleEventData;
use lifecycle_tracker::{LifecycleTrackerContract, LifecycleTrackerContractClient};
use product_registry::types::ProductMetadata;
use product_registry::{ProductRegistryContract, ProductRegistryContractClient};
use shared::errors::Error;
use shared::types::{CertType, LifecycleStage};
use verifier_registry::{VerifierRegistryContract, VerifierRegistryContractClient};

fn sample_metadata(env: &Env, manufacturer: &Address) -> ProductMetadata {
    ProductMetadata {
        name: String::from_str(env, "Solar Inverter X1"),
        description: String::from_str(env, "High-efficiency grid-tied inverter"),
        manufacturer: manufacturer.clone(),
        origin: String::from_str(env, "DE"),
        batch_number: String::from_str(env, "BATCH-2026-01"),
        ipfs_hash: String::from_str(env, "QmCrossContractTestHash"),
        product_type: String::from_str(env, "Electronics"),
        material_list: vec![env, String::from_str(env, "Recycled Aluminum")],
        production_date: 1_700_000_000,
        expiry_date: 0,
    }
}

#[test]
fn test_full_protocol_cross_contract_enforcement() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let manufacturer = Address::generate(&env);
    let holder = Address::generate(&env);
    let v1 = Address::generate(&env);
    let v2 = Address::generate(&env);
    let v3 = Address::generate(&env);
    let rogue_verifier = Address::generate(&env);

    // Deploy SAC stake token and mint XLM-like stake to verifiers
    let token_admin = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(token_admin);
    let token_id = sac.address();
    let token_admin_client = token::StellarAssetClient::new(&env, &token_id);
    for v in [&v1, &v2, &v3] {
        token_admin_client.mint(v, &20_000_000_000);
    }

    // Deploy all protocol contracts
    let prod_id = env.register_contract(None, ProductRegistryContract);
    let prod_client = ProductRegistryContractClient::new(&env, &prod_id);

    let ver_id = env.register_contract(None, VerifierRegistryContract);
    let ver_client = VerifierRegistryContractClient::new(&env, &ver_id);
    ver_client.initialize(&admin, &token_id);

    let att_id = env.register_contract(None, AttestationContract);
    let att_client = AttestationContractClient::new(&env, &att_id);
    att_client.initialize(&admin);
    att_client.set_product_registry(&admin, &prod_id);
    att_client.set_verifier_registry(&admin, &ver_id);
    ver_client.set_attestation_contract(&admin, &att_id);

    let life_id = env.register_contract(None, LifecycleTrackerContract);
    let life_client = LifecycleTrackerContractClient::new(&env, &life_id);
    life_client.initialize(&admin);
    life_client.set_product_registry(&admin, &prod_id);

    let cert_id = env.register_contract(None, GreenTagCertContract);
    let cert_client = GreenTagCertContractClient::new(&env, &cert_id);
    cert_client.initialize(&admin);
    cert_client.set_product_registry(&admin, &prod_id);
    cert_client.set_attestation_contract(&admin, &att_id);

    // Register 3 staked verifiers
    for (i, v) in [&v1, &v2, &v3].iter().enumerate() {
        let name = if i == 0 {
            "Verifier 1"
        } else if i == 1 {
            "Verifier 2"
        } else {
            "Verifier 3"
        };
        ver_client.register_verifier(v, &admin, &String::from_str(&env, name), &10_000_000_000);
    }

    // Register product
    let product_id = prod_client.register_product(&manufacturer, &sample_metadata(&env, &manufacturer));

    // Lifecycle event succeeds for active product
    let event = LifecycleEventData {
        stage: LifecycleStage::RawMaterialExtraction,
        actor: manufacturer.clone(),
        location: String::from_str(&env, "Munich"),
        description: String::from_str(&env, "Sourced recycled aluminum"),
        energy_used: 500,
        fuel_used: 20,
        waste_generated: 5,
        metadata_ipfs: String::from_str(&env, "QmEvent1"),
    };
    life_client.record_event(&manufacturer, &product_id, &event);

    // Certificate issuance fails before attestation approval
    let early_cert = cert_client.try_issue_certificate(
        &admin,
        &product_id,
        &CertType::CarbonNeutral,
        &holder,
        &0,
        &String::from_str(&env, "QmCert"),
    );
    assert_eq!(early_cert.err().unwrap(), Ok(Error::QuorumNotReached));

    // Attestation with unregistered verifier fails
    let mut bad_verifiers: Vec<Address> = Vec::new(&env);
    bad_verifiers.push_back(v1.clone());
    bad_verifiers.push_back(v2.clone());
    bad_verifiers.push_back(rogue_verifier.clone());
    let bad_att = att_client.try_submit_for_attestation(
        &manufacturer,
        &product_id,
        &bad_verifiers,
        &String::from_str(&env, "QmEvidence"),
    );
    assert_eq!(bad_att.err().unwrap(), Ok(Error::VerifierNotActive));

    // Attestation with 3 active verifiers succeeds & reaches quorum
    let mut good_verifiers: Vec<Address> = Vec::new(&env);
    good_verifiers.push_back(v1.clone());
    good_verifiers.push_back(v2.clone());
    good_verifiers.push_back(v3.clone());
    let att_record_id = att_client.submit_for_attestation(
        &manufacturer,
        &product_id,
        &good_verifiers,
        &String::from_str(&env, "QmEvidence"),
    );
    att_client.approve_attestation(&v1, &att_record_id);
    att_client.approve_attestation(&v2, &att_record_id);
    att_client.approve_attestation(&v3, &att_record_id);

    // Reputation is automatically updated on attestation resolution
    let v1_record = ver_client.get_verifier_by_address(&v1);
    let v1_rep = ver_client.get_reputation(&v1_record.id);
    assert_eq!(v1_rep.total_attestations, 1);
    assert_eq!(v1_rep.successful_attestations, 1);

    // Now certificate issuance succeeds!
    let issued_cert_id = cert_client.issue_certificate(
        &admin,
        &product_id,
        &CertType::CarbonNeutral,
        &holder,
        &0,
        &String::from_str(&env, "QmCert"),
    );
    assert_eq!(issued_cert_id, 1);
    assert!(cert_client.verify_certificate(&issued_cert_id));

    // Recalling product blocks subsequent lifecycle events and certificates
    prod_client.recall_product(
        &manufacturer,
        &product_id,
        &String::from_str(&env, "Safety defect"),
    );

    let event2 = LifecycleEventData {
        stage: LifecycleStage::Manufacturing,
        actor: manufacturer.clone(),
        location: String::from_str(&env, "Munich"),
        description: String::from_str(&env, "Assembly"),
        energy_used: 100,
        fuel_used: 10,
        waste_generated: 2,
        metadata_ipfs: String::from_str(&env, "QmEvent2"),
    };
    let blocked_event = life_client.try_record_event(&manufacturer, &product_id, &event2);
    assert_eq!(blocked_event.err().unwrap(), Ok(Error::ProductNotActive));

    let blocked_cert = cert_client.try_issue_certificate(
        &admin,
        &product_id,
        &CertType::RecycledContent,
        &holder,
        &0,
        &String::from_str(&env, "QmCert2"),
    );
    assert_eq!(blocked_cert.err().unwrap(), Ok(Error::ProductNotActive));
}
