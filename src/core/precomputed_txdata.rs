//! Precomputed transaction data types and operations.
//!
//! This module provides types for working with precomputed transaction data, which
//! contains the spent outputs and tranaction hashes used for script validation.
//!
//! # Types
//!
//! The module provides two types:
//!
//! - [`PrecomputedTransactionData`]: An owned precomputed txdata object that manages its own memory
//! - [`PrecomputedTransactionDataRef`]: A borrowed reference to a precomputed txdata object with a specific lifetime
//!
//! Both types implement the [`PrecomputedTransactionDataExt`] trait, providing a unified interface
//! for all precomputed transaction data operations regardless of ownership.
//!
//! # Examples
//!
//! ## Creating a precomputed transaction data object
//!
/// ```no_run
/// # use bitcoinkernel::{prelude::*, Transaction, TxOut, PrecomputedTransactionData};
/// # let tx_bytes = vec![];
/// # let spending_tx = Transaction::new(&tx_bytes).unwrap();
///
/// let precomputed_txdata = PrecomputedTransactionData::new(
///     &spending_tx,
///     &[] as &[TxOut],
/// );
/// ```
use std::{
    error::Error,
    fmt::{self, Display, Formatter},
    marker::PhantomData,
};

use libbitcoinkernel_sys::{
    btck_PrecomputedTransactionData, btck_TransactionOutput,
    btck_precomputed_transaction_data_copy, btck_precomputed_transaction_data_create,
    btck_precomputed_transaction_data_destroy,
};

use crate::{
    ffi::sealed::{AsPtr, FromMutPtr, FromPtr},
    KernelError, TransactionExt, TxOutExt,
};

/// Common operations for precomputed transaction data, implemented by both owned and borrowed types.
///
/// This trait provides shared functionality for [`PrecomputedTransactionData`] and [`PrecomputedTransactionDataRef`],
/// allowing code to work with either owned or borrowed precomputed transaction data.
pub trait PrecomputedTransactionDataExt: AsPtr<btck_PrecomputedTransactionData> {}

/// A precomputed transaction data object used for script verification.
///
/// A precomputed transaction data object contains the transaction hashes used to verify
/// the inputs of the transaction.
///
/// [`PrecomputedTransactionData`] is created from [`crate::Transaction`] and
/// an array of [`crate::TxOut`].
///
/// # Examples
///
/// Creating a simple precomputed transaction data object:
///
/// ```no_run
/// # use bitcoinkernel::{prelude::*, Transaction, TxOut, PrecomputedTransactionData};
/// # let tx_bytes = vec![];
/// # let spending_tx = Transaction::new(&tx_bytes).unwrap();
///
/// let precomputed_txdata = PrecomputedTransactionData::new(
///     &spending_tx,
///     &[] as &[TxOut],
/// );
/// ```
#[derive(Debug)]
pub struct PrecomputedTransactionData {
    inner: *mut btck_PrecomputedTransactionData,
}

unsafe impl Send for PrecomputedTransactionData {}
unsafe impl Sync for PrecomputedTransactionData {}

impl PrecomputedTransactionData {
    /// Creates a new precomputed transaction data object for script verification.
    ///
    /// # Arguments
    ///
    /// * `tx_to` - The transaction containing the input(s) to verify (the spending transaction)
    /// * `spent_outputs` - The outputs being spent by the transaction. For SegWit and Taproot,
    ///   this should contain all outputs spent by all inputs in the transaction. For pre-SegWit,
    ///   this can be empty or contain just the output being spent. The length must either be 0
    ///   or match the number of inputs in the transaction.
    ///
    /// # Returns
    ///
    /// * `Ok(PrecomputedTransactionData)` - Successfully created precomputed transaction data object
    /// * `Err(KernelError::Precomputation(PrecomputationError::SpentOutputsMismatch))`- The
    ///   spent_outputs length is non-zero but doesn't match the number of inputs
    /// * `Err(KernelError::Internal)` - If the precomputed transaction data object could not be created
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bitcoinkernel::{prelude::*, Transaction, TxOut, PrecomputedTransactionData};
    /// # let tx_bytes = vec![];
    /// # let spending_tx = Transaction::new(&tx_bytes).unwrap();
    ///
    /// let precomputed_txdata = PrecomputedTransactionData::new(
    ///     &spending_tx,
    ///     &[] as &[TxOut],
    /// );
    /// ```
    pub fn new(
        tx_to: &impl TransactionExt,
        spent_outputs: &[impl TxOutExt],
    ) -> Result<Self, KernelError> {
        let input_count = tx_to.input_count();

        if !spent_outputs.is_empty() && spent_outputs.len() != input_count {
            return Err(KernelError::Precomputation(
                PrecomputationError::SpentOutputsMismatch,
            ));
        }

        let kernel_spent_outputs: Vec<*const btck_TransactionOutput> =
            spent_outputs.iter().map(|utxo| utxo.as_ptr()).collect();

        let spent_outputs_ptr = if kernel_spent_outputs.is_empty() {
            std::ptr::null_mut()
        } else {
            kernel_spent_outputs.as_ptr() as *mut *const btck_TransactionOutput
        };

        let inner = unsafe {
            btck_precomputed_transaction_data_create(
                tx_to.as_ptr(),
                spent_outputs_ptr,
                spent_outputs.len(),
            )
        };

        if inner.is_null() {
            Err(KernelError::Internal(
                "Failed to create PrecomputedTransactionData".to_string(),
            ))
        } else {
            Ok(PrecomputedTransactionData { inner })
        }
    }

    /// Creates a borrowed reference to this precomputed transaction data object.
    ///
    /// This allows converting from an owned [`PrecomputedTransactionData`] to a
    /// [`PrecomputedTransactionDataRef`] without copying the underlying data.
    ///
    /// # Lifetime
    /// The returned reference is valid for the lifetime of this [`PrecomputedTransactionData`].
    pub fn as_ref(&self) -> PrecomputedTransactionDataRef<'_> {
        unsafe { PrecomputedTransactionDataRef::from_ptr(self.inner as *const _) }
    }
}

impl AsPtr<btck_PrecomputedTransactionData> for PrecomputedTransactionData {
    fn as_ptr(&self) -> *const btck_PrecomputedTransactionData {
        self.inner as *const _
    }
}

impl FromMutPtr<btck_PrecomputedTransactionData> for PrecomputedTransactionData {
    unsafe fn from_ptr(ptr: *mut btck_PrecomputedTransactionData) -> Self {
        PrecomputedTransactionData { inner: ptr }
    }
}

impl PrecomputedTransactionDataExt for PrecomputedTransactionData {}

impl Clone for PrecomputedTransactionData {
    fn clone(&self) -> Self {
        PrecomputedTransactionData {
            inner: unsafe { btck_precomputed_transaction_data_copy(self.inner) },
        }
    }
}

impl Drop for PrecomputedTransactionData {
    fn drop(&mut self) {
        unsafe { btck_precomputed_transaction_data_destroy(self.inner) }
    }
}

/// A borrowed reference to a precomputed transaction data object.
///
/// Provides zero-copy access to precomputed transaction data. It implements [`Copy`],
/// making it cheap to pass around.
///
/// # Lifetime
/// The reference is only valid as long as the data it references remains alive.
///
/// # Thread Safety
/// `PrecomputedTransactionDataRef` is both [`Send`] and [`Sync`].
pub struct PrecomputedTransactionDataRef<'a> {
    inner: *const btck_PrecomputedTransactionData,
    marker: PhantomData<&'a ()>,
}

unsafe impl<'a> Send for PrecomputedTransactionDataRef<'a> {}
unsafe impl<'a> Sync for PrecomputedTransactionDataRef<'a> {}

impl<'a> PrecomputedTransactionDataRef<'a> {
    /// Creates an owned copy of this precomputed transaction data object.
    ///
    /// This allocates a new [`PrecomputedTransactionData`] with its own copy of the
    /// precomputed transaction data.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bitcoinkernel::{prelude::*, Transaction, TxOut, PrecomputedTransactionData};
    /// # let tx_bytes = vec![];
    /// # let spending_tx = Transaction::new(&tx_bytes).unwrap();
    ///
    /// let owned_precomputed_txdata = {
    ///     let precomputed_txdata = PrecomputedTransactionData::new(
    ///         &spending_tx,
    ///         &[] as &[TxOut],
    ///     ).unwrap();
    ///     let precomputed_txdata_ref = precomputed_txdata.as_ref();
    ///     precomputed_txdata_ref.to_owned()  // Survives after precomputed_txdata is dropped
    /// };
    /// ```
    pub fn to_owned(&self) -> PrecomputedTransactionData {
        PrecomputedTransactionData {
            inner: unsafe { btck_precomputed_transaction_data_copy(self.inner) },
        }
    }
}

impl<'a> AsPtr<btck_PrecomputedTransactionData> for PrecomputedTransactionDataRef<'a> {
    fn as_ptr(&self) -> *const btck_PrecomputedTransactionData {
        self.inner
    }
}

impl<'a> FromPtr<btck_PrecomputedTransactionData> for PrecomputedTransactionDataRef<'a> {
    unsafe fn from_ptr(ptr: *const btck_PrecomputedTransactionData) -> Self {
        PrecomputedTransactionDataRef {
            inner: ptr,
            marker: PhantomData,
        }
    }
}

impl<'a> PrecomputedTransactionDataExt for PrecomputedTransactionDataRef<'a> {}

impl<'a> Clone for PrecomputedTransactionDataRef<'a> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<'a> Copy for PrecomputedTransactionDataRef<'a> {}

/// Errors that can occur when creating precomputed transaction data.
#[derive(Debug)]
pub enum PrecomputationError {
    /// The spent_outputs array length doesn't match the input count.
    ///
    /// When spent_outputs is non-empty, it must contain exactly one output
    /// for each input in the transaction.
    SpentOutputsMismatch,
}

impl Display for PrecomputationError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            PrecomputationError::SpentOutputsMismatch => {
                write!(f, "Spent outputs mismatch")
            }
        }
    }
}

impl Error for PrecomputationError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffi::test_utils::{test_owned_trait_requirements, test_ref_trait_requirements};
    use crate::{ScriptPubkey, Transaction, TxOut};

    // Helper to create a dummy context for tests
    fn setup_dummy_txdata() -> (Transaction, Vec<TxOut>) {
        let script_data =
            hex::decode("76a9144bfbaf6afb76cc5771bc6404810d1cc041a6933988ac").unwrap();
        let script_pubkey = ScriptPubkey::try_from(script_data.as_slice()).unwrap();
        let tx_hex = "02000000013f7cebd65c27431a90bba7f796914fe8cc2ddfc3f2cbd6f7e5f2fc854534da95000000006b483045022100de1ac3bcdfb0332207c4a91f3832bd2c2915840165f876ab47c5f8996b971c3602201c6c053d750fadde599e6f5c4e1963df0f01fc0d97815e8157e3d59fe09ca30d012103699b464d1d8bc9e47d4fb1cdaa89a1c5783d68363c4dbc4b524ed3d857148617feffffff02836d3c01000000001976a914fc25d6d5c94003bf5b0c7b640a248e2c637fcfb088ac7ada8202000000001976a914fbed3d9b11183209a57999d54d59f67c019e756c88ac6acb0700";
        let tx = Transaction::new(hex::decode(tx_hex).unwrap().as_slice()).unwrap();
        let dummy_output = TxOut::new(&script_pubkey, 100000);
        let spent = vec![dummy_output];
        (tx, spent)
    }

    test_owned_trait_requirements!(
        test_precomputedtxdata_implementations,
        PrecomputedTransactionData,
        btck_PrecomputedTransactionData
    );

    test_ref_trait_requirements!(
        test_precomputedtxdata_ref_implementations,
        PrecomputedTransactionDataRef<'static>,
        btck_PrecomputedTransactionData
    );

    #[test]
    fn test_precomputedtxdata_clone_send() {
        let (tx, spent) = setup_dummy_txdata();
        let data = PrecomputedTransactionData::new(&tx, &spent).unwrap();

        // Test clone
        let cloned = data.clone();
        assert_ne!(data.as_ptr(), cloned.as_ptr());

        // Test send
        std::thread::spawn(move || {
            let _ = cloned;
        })
        .join()
        .unwrap();
    }

    #[test]
    fn test_precomputedtxdata_ref_copy() {
        let (tx, spent) = setup_dummy_txdata();
        let data = PrecomputedTransactionData::new(&tx, &spent).unwrap();
        let r1 = data.as_ref();
        let r2 = r1;

        assert_eq!(r1.as_ptr(), r2.as_ptr());
    }

    #[test]
    fn test_precomputedtxdata_new_success() {
        let (tx, spent) = setup_dummy_txdata();
        let result = PrecomputedTransactionData::new(&tx, &spent);
        assert!(result.is_ok());
    }

    #[test]
    fn test_precomputedtxdata_mismatch_error() {
        let (tx, mut spent) = setup_dummy_txdata();
        spent.extend_from_within(..);
        let result = PrecomputedTransactionData::new(&tx, &spent);
        assert!(matches!(
            result,
            Err(KernelError::Precomputation(
                PrecomputationError::SpentOutputsMismatch
            ))
        ));
    }

    #[test]
    fn test_precomputedtxdata_as_ref() {
        let (tx, spent) = setup_dummy_txdata();
        let owned = PrecomputedTransactionData::new(&tx, &spent).unwrap();
        let reference = owned.as_ref();

        assert_eq!(owned.as_ptr(), reference.as_ptr());
    }

    #[test]
    fn test_precomputedtxdata_ref_to_owned() {
        let (tx, spent) = setup_dummy_txdata();
        let owned_original = PrecomputedTransactionData::new(&tx, &spent).unwrap();
        let reference = owned_original.as_ref();
        let owned_copy = reference.to_owned();

        assert_ne!(owned_original.as_ptr(), owned_copy.as_ptr());
    }

    #[test]
    fn test_precomputedtxdata_ref_to_owned_survives_drop() {
        let (tx, spent) = setup_dummy_txdata();
        let owned_copy = {
            let owned_original = PrecomputedTransactionData::new(&tx, &spent).unwrap();
            owned_original.as_ref().to_owned()
        };

        assert!(!owned_copy.as_ptr().is_null());
    }

    #[test]
    fn test_owned_and_ref_polymorphism() {
        let (tx, spent) = setup_dummy_txdata();
        let owned = PrecomputedTransactionData::new(&tx, &spent).unwrap();
        let reference = owned.as_ref();

        fn accepts_ext(data: &impl PrecomputedTransactionDataExt) {
            assert!(!data.as_ptr().is_null());
        }

        accepts_ext(&owned);
        accepts_ext(&reference);
    }
}
