use solana_sdk::{
    instruction::{AccountMeta, Instruction},
    pubkey::Pubkey,
    system_program, sysvar,
};
use std::str::FromStr;

// ── Program IDs ──────────────────────────────────────────────────────────

/// Raydium LaunchLab program
pub const LAUNCHPAD_PROGRAM: Pubkey =
    solana_sdk::pubkey!("LanMV9iFKgHLKTQBwr3RhETSjMcwfnBRLeDMBf2NSQR");

/// SPL Token program
pub const TOKEN_PROGRAM: Pubkey =
    solana_sdk::pubkey!("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");

/// Metaplex Token Metadata program
pub const METADATA_PROGRAM: Pubkey =
    solana_sdk::pubkey!("metaqbxxUerdq28cj1RbAWkYQm3ybzjb6a8bt518x1s");

/// Default Raydium platform config
pub const RAYDIUM_PLATFORM: Pubkey =
    solana_sdk::pubkey!("4Bu96XjU84XjPDSpveTVf6LYGCkfW5FK7SNkREWcEfV4");

/// Wrapped SOL mint
pub const WSOL_MINT: Pubkey =
    solana_sdk::pubkey!("So11111111111111111111111111111111111111112");

// ── PDA seeds ────────────────────────────────────────────────────────────

const AUTH_SEED: &[u8] = b"vault_auth_seed";
const CONFIG_SEED: &[u8] = b"global_config";
const POOL_SEED: &[u8] = b"pool";
const POOL_VAULT_SEED: &[u8] = b"pool_vault";
const CPI_EVENT_SEED: &[u8] = b"__event_authority";

// ── Enums ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy)]
pub enum MigrateType {
    Amm = 0,
    Cpmm = 1,
}

#[derive(Debug, Clone, Copy)]
pub enum CpmmCreatorFeeOn {
    OnlyTokenB = 0,
    BothToken = 1,
}

// ── Params ───────────────────────────────────────────────────────────────

pub struct InitializeV2Params {
    pub decimals: u8,
    pub name: String,
    pub symbol: String,
    pub uri: String,
    pub supply: u64,
    pub total_sell_a: u64,
    pub total_fund_raising_b: u64,
    pub migrate_type: MigrateType,
    pub total_locked_amount: u64,
    pub cliff_period: u64,
    pub unlock_period: u64,
    pub cpmm_creator_fee_on: CpmmCreatorFeeOn,
}

// ── PDA helpers ──────────────────────────────────────────────────────────

fn find_auth(program_id: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[AUTH_SEED], program_id).0
}

fn find_config(program_id: &Pubkey, mint_b: &Pubkey, curve_type: u8, index: u16) -> Pubkey {
    Pubkey::find_program_address(
        &[
            CONFIG_SEED,
            mint_b.as_ref(),
            &[curve_type],
            &index.to_le_bytes(),
        ],
        program_id,
    )
    .0
}

fn find_pool(program_id: &Pubkey, mint_a: &Pubkey, mint_b: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(
        &[POOL_SEED, mint_a.as_ref(), mint_b.as_ref()],
        program_id,
    )
    .0
}

fn find_vault(program_id: &Pubkey, pool_id: &Pubkey, mint: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(
        &[POOL_VAULT_SEED, pool_id.as_ref(), mint.as_ref()],
        program_id,
    )
    .0
}

fn find_cpi_event(program_id: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[CPI_EVENT_SEED], program_id).0
}

fn find_metadata(mint: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(
        &[b"metadata", METADATA_PROGRAM.as_ref(), mint.as_ref()],
        &METADATA_PROGRAM,
    )
    .0
}

// ── Instruction data serialization ───────────────────────────────────────

/// Anchor discriminator for initializeV2: sha256("global:initialize_v2")[..8]
const INITIALIZE_V2_DISCRIMINATOR: [u8; 8] = [67, 153, 175, 39, 218, 16, 38, 32];

fn encode_string(buf: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    buf.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    buf.extend_from_slice(bytes);
}

fn encode_u8(buf: &mut Vec<u8>, val: u8) {
    buf.push(val);
}

fn encode_u64(buf: &mut Vec<u8>, val: u64) {
    buf.extend_from_slice(&val.to_le_bytes());
}

fn build_instruction_data(params: &InitializeV2Params) -> Vec<u8> {
    let mut data = Vec::new();

    // Discriminator
    data.extend_from_slice(&INITIALIZE_V2_DISCRIMINATOR);

    // Section 1: decimals, name, symbol, uri
    encode_u8(&mut data, params.decimals);
    encode_string(&mut data, &params.name);
    encode_string(&mut data, &params.symbol);
    encode_string(&mut data, &params.uri);

    // Section 2: curve params (ConstantCurve = index 0)
    encode_u8(&mut data, 0); // ConstantCurve index
    encode_u64(&mut data, params.supply);
    encode_u64(&mut data, params.total_sell_a);
    encode_u64(&mut data, params.total_fund_raising_b);
    encode_u8(&mut data, params.migrate_type as u8);

    // Section 3: vesting + creator fee
    encode_u64(&mut data, params.total_locked_amount);
    encode_u64(&mut data, params.cliff_period);
    encode_u64(&mut data, params.unlock_period);
    encode_u8(&mut data, params.cpmm_creator_fee_on as u8);

    data
}

// ── Public builder ───────────────────────────────────────────────────────

pub fn build_initialize_v2_instruction(
    payer: &Pubkey,
    mint_a: &Pubkey,
    params: &InitializeV2Params,
) -> Instruction {
    let program_id = LAUNCHPAD_PROGRAM;
    let mint_b = WSOL_MINT;

    // Derive PDAs
    let auth = find_auth(&program_id);
    let config_id = find_config(&program_id, &mint_b, 0, 0); // curveType=0, index=0
    let platform_id = RAYDIUM_PLATFORM;
    let pool_id = find_pool(&program_id, mint_a, &mint_b);
    let vault_a = find_vault(&program_id, &pool_id, mint_a);
    let vault_b = find_vault(&program_id, &pool_id, &mint_b);
    let metadata_id = find_metadata(mint_a);
    let cpi_event = find_cpi_event(&program_id);

    let accounts = vec![
        // 0  payer
        AccountMeta::new(*payer, true),
        // 1  creator (same as payer)
        AccountMeta::new_readonly(*payer, false),
        // 2  configId
        AccountMeta::new_readonly(config_id, false),
        // 3  platformId
        AccountMeta::new_readonly(platform_id, false),
        // 4  auth (PDA)
        AccountMeta::new_readonly(auth, false),
        // 5  poolId (PDA, writable)
        AccountMeta::new(pool_id, false),
        // 6  mintA (new mint, signer + writable)
        AccountMeta::new(*mint_a, true),
        // 7  mintB (WSOL)
        AccountMeta::new_readonly(mint_b, false),
        // 8  vaultA
        AccountMeta::new(vault_a, false),
        // 9  vaultB
        AccountMeta::new(vault_b, false),
        // 10 metadataId
        AccountMeta::new(metadata_id, false),
        // 11 tokenProgramA (SPL Token for mint A)
        AccountMeta::new_readonly(TOKEN_PROGRAM, false),
        // 12 tokenProgramB (SPL Token for mint B / WSOL)
        AccountMeta::new_readonly(TOKEN_PROGRAM, false),
        // 13 Metaplex Token Metadata
        AccountMeta::new_readonly(METADATA_PROGRAM, false),
        // 14 System Program
        AccountMeta::new_readonly(system_program::id(), false),
        // 15 Rent sysvar
        AccountMeta::new_readonly(sysvar::rent::id(), false),
        // 16 CPI Event authority (PDA)
        AccountMeta::new_readonly(cpi_event, false),
        // 17 Self program ID
        AccountMeta::new_readonly(program_id, false),
    ];

    let data = build_instruction_data(params);

    Instruction {
        program_id,
        accounts,
        data,
    }
}
