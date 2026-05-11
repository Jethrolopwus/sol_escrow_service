use crate::state::Escrow;
use anchor_lang::prelude::*;
use anchor_spl::token_interface::{
    close_account, transfer_checked, CloseAccount, Mint, TokenAccount, TokenInterface,
    TransferChecked,
};

#[derive(Accounts)]
pub struct Refund<'info> {
    // Alice must sign — only the maker can cancel their own escrow.
    // has_one = maker below enforces this matches escrow.maker.
    #[account(mut)]
    pub maker: Signer<'info>,

    // Only mint_a needed — we're just returning Alice's deposit.
    // No mint_b because no WIF is moving.
    pub mint_a: InterfaceAccount<'info, Mint>,

    // Alice's USDC wallet — tokens return here.
    // No init_if_needed: Alice must already have this ATA (she deposited FROM it).
    #[account(
        mut,
        associated_token::mint      = mint_a,
        associated_token::authority = maker,
    )]
    pub maker_ata_a: InterfaceAccount<'info, TokenAccount>,

    // The escrow state.
    // Same has_one + seeds + bump pattern as Take.
    // Only 7 accounts total → no Box<> needed (stack is fine).
    #[account(
        mut,
        close   = maker,
        has_one = maker,       // signer must match escrow.maker (prevents others cancelling)
        has_one = mint_a,      // prevents passing wrong mint to trick the withdraw
        seeds   = [b"escrow", maker.key().as_ref(), escrow.seed.to_le_bytes().as_ref()],
        bump    = escrow.bump,
    )]
    pub escrow: Account<'info, Escrow>,

    // The vault — everything is withdrawn and account is closed.
    #[account(
        mut,
        associated_token::mint      = mint_a,
        associated_token::authority = escrow,
    )]
    pub vault: InterfaceAccount<'info, TokenAccount>,

    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

impl<'info> Refund<'info> {
    pub fn refund_and_close_vault(&mut self) -> Result<()> {
        // ── Time lock ─────────────────────────────────────────────────────────

        let current_time = Clock::get()?.unix_timestamp;
        let lock_time = self
            .escrow
            .creation_time
            .checked_add(self.escrow.lock_duration)
            .unwrap();
        require!(current_time > lock_time, crate::ErrorCode::EscrowLocked);
        // ─────────────────────────────────────────────────────────────────────

        // ── PDA signer seeds — identical structure to Take ────────────────────
        let signer_seeds: [&[&[u8]]; 1] = [&[
            b"escrow",
            self.maker.key.as_ref(),
            &self.escrow.seed.to_le_bytes()[..],
            &[self.escrow.bump],
        ]];

        // ── Transfer vault → Alice ────────────────────────────────────────────
        let cpi_program = self.token_program.to_account_info();
        let cpi_accounts = TransferChecked {
            from: self.vault.to_account_info(),       // Vault returns USDC
            to: self.maker_ata_a.to_account_info(),   // Back to Alice
            authority: self.escrow.to_account_info(), // PDA signs
            mint: self.mint_a.to_account_info(),
        };

        let cpi_ctx = CpiContext::new_with_signer(cpi_program, cpi_accounts, &signer_seeds);

        transfer_checked(cpi_ctx, self.vault.amount, self.mint_a.decimals)?;

        // ── Close the vault account ───────────────────────────────────────────
        let cpi_program = self.token_program.to_account_info();
        let cpi_accounts = CloseAccount {
            account: self.vault.to_account_info(),
            destination: self.maker.to_account_info(), // Alice gets vault rent back
            authority: self.escrow.to_account_info(),
        };

        let cpi_ctx = CpiContext::new_with_signer(cpi_program, cpi_accounts, &signer_seeds);

        close_account(cpi_ctx)?;

        Ok(())
        // Anchor closes escrow automatically via `close = maker` constraint
    }
}
