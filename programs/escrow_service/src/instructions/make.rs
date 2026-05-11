use crate::state::Escrow;
use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{transfer_checked, Mint, TokenAccount, TokenInterface, TransferChecked},
};

#[derive(Accounts)]
#[instruction(seed: u64)]
pub struct Make<'info> {
    // 1. The maker: signs the tx, pays for all new accounts
    #[account(mut)]
    pub maker: Signer<'info>,

    // 2 & 3. Both token mints — already on-chain, just reading them
    pub mint_a: InterfaceAccount<'info, Mint>, // token being offered
    pub mint_b: InterfaceAccount<'info, Mint>, // token wanted back

    // 4. Maker's current wallet for mint_a — balance will decrease
    #[account(
        mut,
        associated_token::mint      = mint_a,
        associated_token::authority = maker,
    )]
    pub maker_ata_a: InterfaceAccount<'info, TokenAccount>,

    // 5. The escrow PDA — stores deal terms
    #[account(
        init,
        payer  = maker,
        seeds  = [b"escrow", maker.key().as_ref(), seed.to_le_bytes().as_ref()],
        bump,
        space  = 8 + Escrow::INIT_SPACE,   // 8 = Anchor discriminator
    )]
    pub escrow: Account<'info, Escrow>,

    // 6. The vault ATA — escrow PDA is the authority, not the maker
    #[account(
        init,
        payer                       = maker,
        associated_token::mint      = mint_a,
        associated_token::authority = escrow,
    )]
    pub vault: InterfaceAccount<'info, TokenAccount>,

    // Required programs
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

impl<'info> Make<'info> {
    // Called first: writes all deal terms into the escrow account
    pub fn init_escrow(
        &mut self,
        seed: u64,
        receive: u64,
        lock_duration: i64,
        bumps: &MakeBumps,
    ) -> Result<()> {
        self.escrow.set_inner(Escrow {
            seed,
            maker: self.maker.key(),
            mint_a: self.mint_a.key(),
            mint_b: self.mint_b.key(),
            receive,
            bump: bumps.escrow,
            creation_time: Clock::get()?.unix_timestamp,
            lock_duration,
        });
        Ok(())
    }

    // Called second: moves tokens from maker's wallet into the vault
    pub fn deposit(&mut self, deposit: u64) -> Result<()> {
        let cpi_program = self.token_program.to_account_info();

        let cpi_accounts = TransferChecked {
            from: self.maker_ata_a.to_account_info(),
            to: self.vault.to_account_info(),
            authority: self.maker.to_account_info(),
            mint: self.mint_a.to_account_info(),
        };

        // CpiContext::new (no PDA signer) — the maker is a real wallet, signs normally
        let cpi_ctx = CpiContext::new(cpi_program, cpi_accounts);

        transfer_checked(cpi_ctx, deposit, self.mint_a.decimals)?;

        Ok(())
    }
}
