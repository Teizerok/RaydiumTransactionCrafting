mod launchpad;

use solana_client::rpc_client::RpcClient;
use solana_sdk::{
    commitment_config::CommitmentConfig,
    signature::{Keypair, Signer},
    transaction::Transaction,
};
use std::env;

fn main() {
    dotenv::dotenv().ok();

    let rpc_url = env::var("RPC_URL").unwrap_or_else(|_| {
        "https://api.mainnet-beta.solana.com".to_string()
    });

    let private_key_str = env::var("PRIVATE_KEY").expect(
        "PRIVATE_KEY env variable required (base58 encoded secret key)",
    );
    let payer_bytes = bs58::decode(&private_key_str)
        .into_vec()
        .expect("Invalid base58 private key");
    let payer = Keypair::from_bytes(&payer_bytes).expect("Invalid keypair bytes");

    println!("Payer: {}", payer.pubkey());

    let client = RpcClient::new_with_commitment(&rpc_url, CommitmentConfig::confirmed());

    // --- Parameters ---
    let mint_a_keypair = Keypair::new();
    println!("New Mint A (token to create): {}", mint_a_keypair.pubkey());

    let params = launchpad::InitializeV2Params {
        decimals: 6,
        name: "My Launchpad Token".to_string(),
        symbol: "MLT".to_string(),
        uri: "https://example.com/metadata.json".to_string(),
        supply: 1_000_000_000_000_000,        // 1B tokens (with 6 decimals)
        total_sell_a: 793_100_000_000_000,     // ~79.3% sold on bonding curve
        total_fund_raising_b: 85_000_000_000,  // 85 SOL
        migrate_type: launchpad::MigrateType::Amm,
        total_locked_amount: 0,
        cliff_period: 0,
        unlock_period: 0,
        cpmm_creator_fee_on: launchpad::CpmmCreatorFeeOn::OnlyTokenB,
    };

    let ix = launchpad::build_initialize_v2_instruction(
        &payer.pubkey(),
        &mint_a_keypair.pubkey(),
        &params,
    );

    println!("\n--- Instruction built ---");
    println!("Program ID: {}", ix.program_id);
    println!("Accounts count: {}", ix.accounts.len());
    println!("Data length: {} bytes", ix.data.len());

    // --- Send transaction ---
    println!("\nFetching latest blockhash...");
    let recent_blockhash = client
        .get_latest_blockhash()
        .expect("Failed to get latest blockhash");

    let tx = Transaction::new_signed_with_payer(
        &[ix],
        Some(&payer.pubkey()),
        &[&payer, &mint_a_keypair],
        recent_blockhash,
    );

    println!("Sending transaction...");
    match client.send_and_confirm_transaction(&tx) {
        Ok(signature) => {
            println!("Transaction confirmed!");
            println!("Signature: {signature}");
            println!(
                "Explorer: https://solscan.io/tx/{signature}"
            );
        }
        Err(e) => {
            eprintln!("Transaction failed: {e}");
            std::process::exit(1);
        }
    }
}
