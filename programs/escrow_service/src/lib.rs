use anchor_lang::prelude::*;

mod instructions;
mod state;

use instructions::*;

declare_id!("9gDjVBSfCiTRPnZXQtxFMBsASBSSWR6n9rszKvSBoQ5D");

#[program]
pub mod anchor_escrow {
    use super::*;

    /// Creates an escrow offer. Initialises state and deposits maker's tokens.
    pub fn make(
        ctx: Context<Make>,
        seed: u64,
        deposit: u64,
        receive: u64,
        lock_duration: i64,
    ) -> Result<()> {
        ctx.accounts
            .init_escrow(seed, receive, lock_duration, &ctx.bumps)?;
        ctx.accounts.deposit(deposit)
    }

    /// Cancels the offer. Returns the vault tokens to the maker.
    pub fn refund(ctx: Context<Refund>) -> Result<()> {
        ctx.accounts.refund_and_close_vault()
    }

    /// Accepts the offer. Taker sends mint_b to maker; vault sends mint_a to taker.
    pub fn take(ctx: Context<Take>) -> Result<()> {
        ctx.accounts.deposit()?;
        ctx.accounts.withdraw_and_close_vault()
    }
}

#[error_code]
pub enum ErrorCode {
    #[msg("Escrow is still locked")]
    EscrowLocked,
}
