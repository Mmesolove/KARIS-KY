//! Tests for contract-address admin detection in [`LiquifactEscrow::init`].
//!
//! When the `admin` parameter resolves to a deployed contract (WASM or Stellar Asset Contract),
//! `init` must:
//!
//! - Emit [`AdminIsContractWarning`] (if `reject_contract_admin` is `None` or `Some(false)`).
//! - Fail with [`EscrowError::ContractAdminRejected`] (error code 181) when
//!   `reject_contract_admin = Some(true)`.
//!
//! A regular `Address::generate` (account address) must produce **no** `AdminIsContractWarning`
//! event.

use super::*;
use crate::{AdminIsContractWarning, EscrowError};
use soroban_sdk::{
    symbol_short,
    testutils::{Address as _, Events},
    Address, Env,
};

// ---------------------------------------------------------------------------
// Helper: call init with all required params and an explicit admin address.
// ---------------------------------------------------------------------------

fn init_with_admin<'a>(
    env: &'a Env,
    admin: &Address,
    reject_contract_admin: Option<bool>,
) -> LiquifactEscrowClient<'a> {
    env.mock_all_auths();
    let client = deploy(env);
    let sme = Address::generate(env);
    let (token, treasury) = free_addresses(env);

    client.init(
        admin,
        &soroban_sdk::String::from_str(env, "SECTEST"),
        &sme,
        &1_000_000i128,
        &500i64,
        &0u64,
        &token,
        &None, // registry
        &treasury,
        &None, // yield_tiers
        &None, // min_contribution
        &None, // max_unique_investors
        &None, // max_per_investor
        &None, // legal_hold_clear_delay
        &None, // funding_deadline
        &None, // max_funding_rate
        &None, // yield_slippage_threshold
        &None, // settlement_notifier_contract
        &None, // kyc_provider_contract
        &None, // admin_roles
        &reject_contract_admin,
    );

    client
}

// ---------------------------------------------------------------------------
// Test 1: AdminIsContractWarning is emitted when admin is a contract address
// ---------------------------------------------------------------------------

/// Registers a second escrow instance so its address is a deployed WASM contract,
/// then uses that address as the admin of a **new** escrow. Verifies that
/// `AdminIsContractWarning` is the **first** event emitted by `init`.
#[test]
fn test_admin_is_contract_emits_warning_event() {
    let env = Env::default();
    env.mock_all_auths();

    // Use a deployed contract address as admin.
    let contract_admin = deploy_id(&env);

    let client = deploy(&env);
    let sme = Address::generate(&env);
    let (token, treasury) = free_addresses(&env);

    client.init(
        &contract_admin,
        &soroban_sdk::String::from_str(&env, "SECTEST"),
        &sme,
        &1_000_000i128,
        &500i64,
        &0u64,
        &token,
        &None, // registry
        &treasury,
        &None, // yield_tiers
        &None, // min_contribution
        &None, // max_unique_investors
        &None, // max_per_investor
        &None, // legal_hold_clear_delay
        &None, // funding_deadline
        &None, // max_funding_rate
        &None, // yield_slippage_threshold
        &None, // settlement_notifier_contract
        &None, // kyc_provider_contract
        &None, // admin_roles
        &None, // reject_contract_admin — warn, do not reject
    );

    let all_events = env.events().all();
    // The first event should be the AdminIsContractWarning (emitted before EscrowInitialized).
    let first_event = all_events.events().first().expect("at least one event").clone();

    let expected = AdminIsContractWarning {
        name: symbol_short!("adm_warn"),
        invoice_id: symbol_short!("pending"),
        admin: contract_admin,
    }
    .to_xdr(&env, &client.address);

    assert_eq!(
        first_event, expected,
        "first event should be AdminIsContractWarning when admin is a contract"
    );
}

// ---------------------------------------------------------------------------
// Test 2: No AdminIsContractWarning for regular account addresses
// ---------------------------------------------------------------------------

/// A freshly generated `Address` (account address) as admin must **not** trigger
/// `AdminIsContractWarning`. Only `EscrowInitialized` should appear in the event log.
#[test]
fn test_account_admin_no_warning_event() {
    let env = Env::default();
    env.mock_all_auths();

    // Regular generated address — not a contract.
    let account_admin = Address::generate(&env);

    let client = deploy(&env);
    let sme = Address::generate(&env);
    let (token, treasury) = free_addresses(&env);

    client.init(
        &account_admin,
        &soroban_sdk::String::from_str(&env, "NOWARNTST"),
        &sme,
        &1_000_000i128,
        &500i64,
        &0u64,
        &token,
        &None, // registry
        &treasury,
        &None, // yield_tiers
        &None, // min_contribution
        &None, // max_unique_investors
        &None, // max_per_investor
        &None, // legal_hold_clear_delay
        &None, // funding_deadline
        &None, // max_funding_rate
        &None, // yield_slippage_threshold
        &None, // settlement_notifier_contract
        &None, // kyc_provider_contract
        &None, // admin_roles
        &None, // reject_contract_admin
    );

    let all_events = env.events().all();
    // Verify no AdminIsContractWarning event is present.
    let has_warning = all_events.events().iter().any(|ev| {
        ev.clone()
            == AdminIsContractWarning {
                name: symbol_short!("adm_warn"),
                invoice_id: symbol_short!("pending"),
                admin: account_admin.clone(),
            }
            .to_xdr(&env, &client.address)
    });

    assert!(
        !has_warning,
        "AdminIsContractWarning must not be emitted for a regular account admin"
    );
}

// ---------------------------------------------------------------------------
// Test 3: reject_contract_admin = Some(true) fails with ContractAdminRejected
// ---------------------------------------------------------------------------

/// When `reject_contract_admin = Some(true)`, passing a contract address as admin
/// must fail with [`EscrowError::ContractAdminRejected`] (error code 181).
#[test]
fn test_reject_contract_admin_flag_fails_with_error_181() {
    let env = Env::default();
    env.mock_all_auths();

    // Use a deployed contract address as admin.
    let contract_admin = deploy_id(&env);

    let client = deploy(&env);
    let sme = Address::generate(&env);
    let (token, treasury) = free_addresses(&env);

    let result = client.try_init(
        &contract_admin,
        &soroban_sdk::String::from_str(&env, "REJTEST"),
        &sme,
        &1_000_000i128,
        &500i64,
        &0u64,
        &token,
        &None, // registry
        &treasury,
        &None,       // yield_tiers
        &None,       // min_contribution
        &None,       // max_unique_investors
        &None,       // max_per_investor
        &None,       // legal_hold_clear_delay
        &None,       // funding_deadline
        &None,       // max_funding_rate
        &None,       // yield_slippage_threshold
        &None,       // settlement_notifier_contract
        &None,       // kyc_provider_contract
        &None,       // admin_roles
        &Some(true), // reject_contract_admin = true
    );

    assert_contract_error(result, EscrowError::ContractAdminRejected);
}

// ---------------------------------------------------------------------------
// Test 4: reject_contract_admin = Some(false) allows contract admin with warning
// ---------------------------------------------------------------------------

/// `reject_contract_admin = Some(false)` is the same as `None` — it allows the
/// contract admin but still emits `AdminIsContractWarning`.
#[test]
fn test_reject_contract_admin_false_emits_warning_not_error() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_admin = deploy_id(&env);
    let client = init_with_admin(&env, &contract_admin, Some(false));

    let all_events = env.events().all();
    let first_event = all_events.events().first().expect("at least one event").clone();

    let expected = AdminIsContractWarning {
        name: symbol_short!("adm_warn"),
        invoice_id: symbol_short!("pending"),
        admin: contract_admin,
    }
    .to_xdr(&env, &client.address);

    assert_eq!(
        first_event, expected,
        "AdminIsContractWarning must still be emitted when reject_contract_admin = Some(false)"
    );
}

// ---------------------------------------------------------------------------
// Test 5: reject_contract_admin = Some(true) with account admin succeeds
// ---------------------------------------------------------------------------

/// When `reject_contract_admin = Some(true)` but admin is a regular account,
/// the flag has no effect and `init` succeeds normally (no warning, no error).
#[test]
fn test_reject_contract_admin_true_with_account_admin_succeeds() {
    let env = Env::default();
    env.mock_all_auths();

    // Regular account address.
    let account_admin = Address::generate(&env);

    // Should not panic.
    let client = init_with_admin(&env, &account_admin, Some(true));

    let all_events = env.events().all();
    // No AdminIsContractWarning should be present.
    let has_warning = all_events.events().iter().any(|ev| {
        ev.clone()
            == AdminIsContractWarning {
                name: symbol_short!("adm_warn"),
                invoice_id: symbol_short!("pending"),
                admin: account_admin.clone(),
            }
            .to_xdr(&env, &client.address)
    });
    assert!(
        !has_warning,
        "no AdminIsContractWarning for account admin, even with reject_contract_admin = true"
    );
}
