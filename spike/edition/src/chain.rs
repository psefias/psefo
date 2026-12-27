//! An Ethereum in memory: no network, no wallet, no money.
use crate::{Edition, R};
use alloy_sol_types::{SolCall, SolInterface, sol};
use revm::context::result::{ExecutionResult, Output};
use revm::database::{CacheDB, EmptyDB};
use revm::primitives::{Address, Bytes, TxKind};
use revm::{Context, ExecuteCommitEvm, MainBuilder, MainContext, context::TxEnv};

sol! {
    #[derive(Debug)]
    contract Editions {
        struct Revision { bytes32 root; uint64 size; uint64 time; string reason; }
        error NotThePublisher();
        error NotAPublishedEdition();
        error ACorrectionNeedsAReason();
        error AFirstRevisionHasNoReason();
        error NoSuchRevision();
        function publish(string book, uint32 number, bytes32 root, uint64 size, bytes32[] proof, string reason);
        function revisions(string book, uint32 number) returns (uint256);
        function edition(string book, uint32 number, uint32 revision) returns (Revision);
        function contains(string book, uint32 number, uint32 revision, bytes part, uint64 index, bytes32[] proof) returns (bool);
    }
}
pub const PSEFIA: Address = Address::repeat_byte(0x11);
pub const OTHER: Address = Address::repeat_byte(0x22);

pub struct Chain {
    db: CacheDB<EmptyDB>,
    nonce: [u64; 2],
    at: Address,
    pub deploy_gas: u64,
}
impl Chain {
    pub fn new() -> R<Self> {
        let mut c = Self { db: CacheDB::new(EmptyDB::default()), nonce: [0; 2], at: Address::ZERO, deploy_gas: 0 };
        let code: Bytes = include_str!("../contract/Editions.bin").trim().parse()?;
        match c.send(PSEFIA, TxKind::Create, code)? {
            ExecutionResult::Success { gas, output: Output::Create(_, Some(at)), .. } => {
                (c.at, c.deploy_gas) = (at, gas.tx_gas_used())
            }
            r => return Err(format!("not deployed: {r:?}").into()),
        }
        Ok(c)
    }
    fn send(&mut self, from: Address, to: TxKind, data: Bytes) -> R<ExecutionResult> {
        let nonce = &mut self.nonce[usize::from(from != PSEFIA)];
        let tx = TxEnv::builder()
            .caller(from)
            .kind(to)
            .data(data)
            .nonce(*nonce)
            .gas_limit(10_000_000)
            .build()
            .map_err(|e| format!("{e:?}"))?;
        *nonce += 1;
        let mut evm = Context::mainnet().with_db(&mut self.db).build_mainnet();
        Ok(evm.transact_commit(tx)?)
    }
    /// The answer and the gas, or the name of the refusal.
    pub fn call<C: SolCall>(&mut self, from: Address, call: C) -> R<(C::Return, u64)> {
        match self.send(from, TxKind::Call(self.at), call.abi_encode().into())? {
            ExecutionResult::Success { gas, output, .. } => Ok((C::abi_decode_returns(output.data())?, gas.tx_gas_used())),
            ExecutionResult::Revert { output, .. } => Err(format!("{:?}", Editions::EditionsErrors::abi_decode(&output)?).into()),
            r => Err(format!("{r:?}").into()),
        }
    }
    pub fn publish(&mut self, from: Address, e: &Edition, reason: &str) -> R<u64> {
        let call = Editions::publishCall {
            book: e.book.clone(),
            number: e.number,
            root: e.root().into(),
            size: e.parts.len() as u64,
            proof: e.proof(0)?.into_iter().map(Into::into).collect(),
            reason: reason.into(),
        };
        Ok(self.call(from, call)?.1)
    }
    /// Whether these bytes are part `index` of the edition that the contract keeps.
    pub fn contains(&mut self, e: &Edition, part: &[u8], index: usize) -> R<(bool, u64)> {
        let call = Editions::containsCall {
            book: e.book.clone(),
            number: e.number,
            revision: e.revision,
            part: part.to_vec().into(),
            index: index as u64,
            proof: e.proof(index)?.into_iter().map(Into::into).collect(),
        };
        self.call(OTHER, call)
    }
}
