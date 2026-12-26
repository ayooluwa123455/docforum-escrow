use docforum_escrow::{
    Error, EscrowContract, EscrowContractClient, EscrowStatus, MAX_GET_ESCROWS, MAX_GET_STATUSES,
};
use soroban_sdk::{testutils::Address as _, token::StellarAssetClient, Address, Env, String, Vec};

#[test]
fn bulk_queries_return_records_unknowns_and_next_id() {
    let env = Env::default();
    env.mock_all_auths();
    let token = env
        .register_stellar_asset_contract_v2(Address::generate(&env))
        .address();
    let payer = Address::generate(&env);
    let payee = Address::generate(&env);
    let releaser = Address::generate(&env);
    soroban_sdk::token::StellarAssetClient::new(&env, &token).mint(&payer, &100);
    let contract_id = env.register(
        EscrowContract,
        (Vec::<Address>::new(&env), Address::generate(&env)),
    );
    let client = EscrowContractClient::new(&env, &contract_id);
    assert_eq!(client.next_escrow_id(), 0);
    let id = client.create_escrow(
        &payer,
        &payee,
        &token,
        &100,
        &String::from_str(&env, "bulk-query"),
        &releaser,
        &None,
        &false,
        &None,
        &None,
        &None,
    );
    assert_eq!(client.next_escrow_id(), 1);
    let ids = soroban_sdk::vec![&env, id, 999];
    let records = client.get_escrows(&ids);
    assert_eq!(records.len(), 2);
    assert_eq!(
        records.get(0).unwrap().unwrap().status,
        EscrowStatus::Funded
    );
    assert!(records.get(1).unwrap().is_none());
}

#[test]
fn bulk_query_cap_is_enforced_before_reads() {
    let env = Env::default();
    env.mock_all_auths();
    let mut ids = Vec::new(&env);
    for id in 0..=MAX_GET_ESCROWS {
        ids.push_back(id as u64);
    }
    let contract_id = env.register(
        EscrowContract,
        (Vec::<Address>::new(&env), Address::generate(&env)),
    );
    let client = EscrowContractClient::new(&env, &contract_id);
    assert!(matches!(
        client.try_get_escrows(&ids),
        Err(Ok(Error::BatchTooLarge))
    ));
}

#[test]
fn get_statuses_returns_mixed_statuses_unknowns_and_duplicates_in_order() {
    let env = Env::default();
    env.mock_all_auths();
    let token = env
        .register_stellar_asset_contract_v2(Address::generate(&env))
        .address();
    let payer = Address::generate(&env);
    let payee = Address::generate(&env);
    let releaser = Address::generate(&env);
    StellarAssetClient::new(&env, &token).mint(&payer, &1_000);
    let contract_id = env.register(
        EscrowContract,
        (Vec::<Address>::new(&env), Address::generate(&env)),
    );
    let client = EscrowContractClient::new(&env, &contract_id);

    let funded = client.create_escrow(
        &payer,
        &payee,
        &token,
        &100,
        &String::from_str(&env, "status-funded"),
        &releaser,
        &None,
        &false,
        &None,
        &None,
        &None,
    );
    let released = client.create_escrow(
        &payer,
        &payee,
        &token,
        &100,
        &String::from_str(&env, "status-released"),
        &releaser,
        &None,
        &false,
        &None,
        &None,
        &None,
    );
    client.release(&released, &releaser);
    let refunded = client.create_escrow(
        &payer,
        &payee,
        &token,
        &100,
        &String::from_str(&env, "status-refunded"),
        &releaser,
        &None,
        &false,
        &None,
        &None,
        &None,
    );
    client.refund(&refunded, &releaser);
    let cancelled = client.create_escrow_with_acceptance(
        &payer,
        &payee,
        &token,
        &100,
        &String::from_str(&env, "status-cancelled"),
        &releaser,
        &None,
        &true,
        &None,
    );
    client.cancel(&cancelled, &payer);

    // Settled records are reclaimed; only their Status entry survives (ADR 0013).
    assert_eq!(funded, 0);
    for id in [released, refunded, cancelled] {
        assert!(matches!(
            client.try_get_escrow(&id),
            Err(Ok(Error::NotFound))
        ));
    }

    let unknown = 999;
    let ids =
        soroban_sdk::vec![&env, cancelled, funded, unknown, released, funded, refunded, unknown];
    let statuses = client.get_statuses(&ids);
    assert_eq!(statuses.len(), ids.len());
    let expected = [
        Some(EscrowStatus::Cancelled),
        Some(EscrowStatus::Funded),
        None,
        Some(EscrowStatus::Released),
        Some(EscrowStatus::Funded),
        Some(EscrowStatus::Refunded),
        None,
    ];
    for (index, expected_status) in expected.iter().enumerate() {
        assert_eq!(
            statuses.get(u32::try_from(index).unwrap()).unwrap(),
            expected_status.clone(),
            "batch answer at index {index}"
        );
    }

    // Every non-None answer agrees with the single-id query; None is exactly
    // "never created", not "settled".
    for (id, status) in [
        (funded, EscrowStatus::Funded),
        (released, EscrowStatus::Released),
        (refunded, EscrowStatus::Refunded),
        (cancelled, EscrowStatus::Cancelled),
    ] {
        assert_eq!(client.get_status(&id), status);
    }
    assert!(matches!(
        client.try_get_status(&unknown),
        Err(Ok(Error::NotFound))
    ));
}

#[test]
fn get_statuses_accepts_the_cap_and_rejects_one_more_before_reads() {
    let env = Env::default();
    env.mock_all_auths();
    let token = env
        .register_stellar_asset_contract_v2(Address::generate(&env))
        .address();
    let payer = Address::generate(&env);
    let payee = Address::generate(&env);
    let releaser = Address::generate(&env);
    StellarAssetClient::new(&env, &token).mint(&payer, &(100 * i128::from(MAX_GET_STATUSES)));
    let contract_id = env.register(
        EscrowContract,
        (Vec::<Address>::new(&env), Address::generate(&env)),
    );
    let client = EscrowContractClient::new(&env, &contract_id);

    // Every id holds a Status entry: distinct persistent reads are the worst
    // case for the read-only simulation budget.
    let mut ids = Vec::new(&env);
    for index in 0..MAX_GET_STATUSES {
        let id = client.create_escrow(
            &payer,
            &payee,
            &token,
            &100,
            &String::from_str(&env, "cap-status"),
            &releaser,
            &None,
            &false,
            &None,
            &None,
            &None,
        );
        assert_eq!(id, u64::from(index));
        ids.push_back(id);
    }

    let statuses = client.get_statuses(&ids);
    assert_eq!(statuses.len(), MAX_GET_STATUSES);
    assert!(statuses
        .iter()
        .all(|status| status == Some(EscrowStatus::Funded)));
    let read_entries = || {
        let resources = env.cost_estimate().resources();
        resources.memory_read_entries + resources.disk_read_entries
    };
    let full_batch_reads = read_entries();
    // Mainnet allows 400 footprint ledger entries per transaction; keep at
    // least 30% headroom at the cap (128 status reads plus the shared instance
    // entry).
    assert!(
        full_batch_reads <= 400 * 70 / 100,
        "get_statuses at cap used {full_batch_reads} footprint entries"
    );

    ids.push_back(u64::from(MAX_GET_STATUSES));
    assert!(matches!(
        client.try_get_statuses(&ids),
        Err(Ok(Error::BatchTooLarge))
    ));
    // The over-cap call is refused before it reads any Status entry: it uses
    // only the two fixed entries every query touches, not the cap's 128 more.
    let rejected_reads = read_entries();
    assert_eq!(
        rejected_reads, 2,
        "over-cap call should stop before status reads (full batch read {full_batch_reads})"
    );
}
