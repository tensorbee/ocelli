/// The error type for JPEG XL entropy decoders.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// Bitstream-level error.
    Bitstream(jxl_bitstream::Error),
    /// LZ77 decoder is being used where it's not allowed.
    Lz77NotAllowed,
    /// The mutable LZ77 history exceeded its workspace budget.
    Lz77HistoryBudget(jxl_grid::OutOfMemory),
    /// The allocator could not reserve the LZ77 history.
    Lz77HistoryAllocation(std::collections::TryReserveError),
    /// Decoded ANS distribution is invalid.
    InvalidAnsHistogram,
    /// ANS stream checksum verification has failed.
    InvalidAnsStream,
    /// The shared ANS histogram descriptor table exceeded its budget.
    AnsDescriptorsBudget(jxl_grid::OutOfMemory),
    /// The allocator could not reserve the ANS histogram descriptors.
    AnsDescriptorsAllocation(std::collections::TryReserveError),
    /// The temporary ANS distribution exceeded its workspace budget.
    AnsDistributionBudget(jxl_grid::OutOfMemory),
    /// The allocator could not reserve the temporary ANS distribution.
    AnsDistributionAllocation(std::collections::TryReserveError),
    /// The retained ANS bucket table exceeded its workspace budget.
    AnsBucketsBudget(jxl_grid::OutOfMemory),
    /// The allocator could not reserve the retained ANS buckets.
    AnsBucketsAllocation(std::collections::TryReserveError),
    /// The temporary ANS alias-building buckets exceeded their workspace budget.
    AnsWorkingBucketsBudget(jxl_grid::OutOfMemory),
    /// The allocator could not reserve the temporary ANS alias-building buckets.
    AnsWorkingBucketsAllocation(std::collections::TryReserveError),
    /// Hybrid integer configuration is invalid.
    InvalidIntegerConfig {
        split_exponent: u32,
        msb_in_token: u32,
        lsb_in_token: Option<u32>,
    },
    /// Integer configuration table exceeded its workspace budget.
    IntegerConfigsBudget(jxl_grid::OutOfMemory),
    /// The allocator could not reserve the integer configuration table.
    IntegerConfigsAllocation(std::collections::TryReserveError),
    /// Decoded permutation is invalid.
    InvalidPermutation,
    /// Permutation workspace exceeded its budget.
    PermutationBudget(jxl_grid::OutOfMemory),
    /// The allocator could not reserve permutation workspace.
    PermutationAllocation(std::collections::TryReserveError),
    /// Decoded Brotli histogram is invalid.
    InvalidPrefixHistogram,
    /// Prefix alphabet count table exceeded its budget.
    PrefixCountsBudget(jxl_grid::OutOfMemory),
    /// The allocator could not reserve the prefix alphabet count table.
    PrefixCountsAllocation(std::collections::TryReserveError),
    /// The shared prefix histogram descriptor table exceeded its budget.
    PrefixDescriptorsBudget(jxl_grid::OutOfMemory),
    /// The allocator could not reserve the prefix histogram descriptors.
    PrefixDescriptorsAllocation(std::collections::TryReserveError),
    /// The prefix histogram top-level lookup table exceeded its budget.
    PrefixToplevelBudget(jxl_grid::OutOfMemory),
    /// The allocator could not reserve the prefix histogram top-level table.
    PrefixToplevelAllocation(std::collections::TryReserveError),
    /// The retained prefix secondary lookup table exceeded its workspace budget.
    PrefixSecondaryBudget(jxl_grid::OutOfMemory),
    /// The allocator could not reserve the prefix secondary lookup table.
    PrefixSecondaryAllocation(std::collections::TryReserveError),
    /// The temporary ordered prefix table exceeded its budget.
    PrefixOrderedEntriesBudget(jxl_grid::OutOfMemory),
    /// The allocator could not reserve the temporary ordered prefix table.
    PrefixOrderedEntriesAllocation(std::collections::TryReserveError),
    /// The temporary prefix code length vector exceeded its budget.
    PrefixCodeLengthsBudget(jxl_grid::OutOfMemory),
    /// The allocator could not reserve the temporary prefix code lengths.
    PrefixCodeLengthsAllocation(std::collections::TryReserveError),
    /// The temporary prefix symbol groups exceeded their budget.
    PrefixGroupedSymbolsBudget(jxl_grid::OutOfMemory),
    /// The allocator could not reserve the temporary prefix symbol groups.
    PrefixGroupedSymbolsAllocation(std::collections::TryReserveError),
    /// Entropy decoder clone exceeded its workspace budget.
    DecoderCloneBudget(jxl_grid::OutOfMemory),
    /// The allocator could not reserve a copied entropy decoder vector.
    DecoderCloneAllocation(std::collections::TryReserveError),
    /// Prefix code symbol is too large.
    PrefixSymbolTooLarge(usize),
    /// Decoded cluster ID is invalid.
    InvalidCluster(u32),
    /// The context-to-cluster map exceeded its workspace budget.
    ClusterMapBudget(jxl_grid::OutOfMemory),
    /// The allocator could not reserve the context-to-cluster map.
    ClusterMapAllocation(std::collections::TryReserveError),
    /// Distribution cluster has a hole.
    ClusterHole {
        num_expected_clusters: u32,
        num_actual_clusters: u32,
    },
    /// LZ77 repeat symbol encountered without decoding any symbols.
    UnexpectedLz77Repeat,
    /// Decoded LZ77 symbol is invalid.
    InvalidLz77Symbol,
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Bitstream(err) => Some(err),
            Self::Lz77HistoryBudget(err) => Some(err),
            Self::Lz77HistoryAllocation(err) => Some(err),
            Self::AnsDescriptorsBudget(err) => Some(err),
            Self::AnsDescriptorsAllocation(err) => Some(err),
            Self::AnsDistributionBudget(err) => Some(err),
            Self::AnsDistributionAllocation(err) => Some(err),
            Self::AnsBucketsBudget(err) => Some(err),
            Self::AnsBucketsAllocation(err) => Some(err),
            Self::AnsWorkingBucketsBudget(err) => Some(err),
            Self::AnsWorkingBucketsAllocation(err) => Some(err),
            Self::IntegerConfigsBudget(err) => Some(err),
            Self::IntegerConfigsAllocation(err) => Some(err),
            Self::PermutationBudget(err) => Some(err),
            Self::PermutationAllocation(err) => Some(err),
            Self::PrefixCountsBudget(err) => Some(err),
            Self::PrefixCountsAllocation(err) => Some(err),
            Self::PrefixDescriptorsBudget(err) => Some(err),
            Self::PrefixDescriptorsAllocation(err) => Some(err),
            Self::PrefixToplevelBudget(err) => Some(err),
            Self::PrefixToplevelAllocation(err) => Some(err),
            Self::PrefixSecondaryBudget(err) => Some(err),
            Self::PrefixSecondaryAllocation(err) => Some(err),
            Self::PrefixOrderedEntriesBudget(err) => Some(err),
            Self::PrefixOrderedEntriesAllocation(err) => Some(err),
            Self::PrefixCodeLengthsBudget(err) => Some(err),
            Self::PrefixCodeLengthsAllocation(err) => Some(err),
            Self::PrefixGroupedSymbolsBudget(err) => Some(err),
            Self::PrefixGroupedSymbolsAllocation(err) => Some(err),
            Self::DecoderCloneBudget(err) => Some(err),
            Self::DecoderCloneAllocation(err) => Some(err),
            Self::ClusterMapBudget(err) => Some(err),
            Self::ClusterMapAllocation(err) => Some(err),
            _ => None,
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bitstream(err) => write!(f, "error from bitstream: {err}"),
            Self::Lz77NotAllowed => write!(f, "LZ77-enabled decoder when it is not allowed"),
            Self::Lz77HistoryBudget(err) => write!(f, "LZ77 history budget: {err}"),
            Self::Lz77HistoryAllocation(err) => write!(f, "LZ77 history allocation: {err}"),
            Self::InvalidAnsHistogram => write!(f, "invalid ANS distribution"),
            Self::InvalidAnsStream => write!(f, "ANS stream verification failed"),
            Self::AnsDescriptorsBudget(err) => write!(f, "ANS histogram descriptor budget: {err}"),
            Self::AnsDescriptorsAllocation(err) => {
                write!(f, "ANS histogram descriptor allocation: {err}")
            }
            Self::AnsDistributionBudget(err) => write!(f, "ANS distribution scratch budget: {err}"),
            Self::AnsDistributionAllocation(err) => {
                write!(f, "ANS distribution scratch allocation: {err}")
            }
            Self::AnsBucketsBudget(err) => write!(f, "ANS bucket table budget: {err}"),
            Self::AnsBucketsAllocation(err) => write!(f, "ANS bucket table allocation: {err}"),
            Self::AnsWorkingBucketsBudget(err) => write!(f, "ANS alias working bucket budget: {err}"),
            Self::AnsWorkingBucketsAllocation(err) => {
                write!(f, "ANS alias working bucket allocation: {err}")
            }
            Self::InvalidIntegerConfig {
                split_exponent,
                msb_in_token,
                lsb_in_token,
            } => write!(
                f,
                "invalid hybrid integer configuration; {} + {msb_in_token} > {split_exponent}",
                lsb_in_token.unwrap_or(0)
            ),
            Self::IntegerConfigsBudget(err) => {
                write!(f, "integer configuration table budget: {err}")
            }
            Self::IntegerConfigsAllocation(err) => {
                write!(f, "integer configuration table allocation: {err}")
            }
            Self::InvalidPermutation => write!(f, "invalid permutation"),
            Self::PermutationBudget(err) => write!(f, "permutation workspace budget: {err}"),
            Self::PermutationAllocation(err) => write!(f, "permutation allocation: {err}"),
            Self::InvalidPrefixHistogram => write!(f, "invalid Brotli prefix code"),
            Self::PrefixCountsBudget(err) => write!(f, "prefix alphabet count budget: {err}"),
            Self::PrefixCountsAllocation(err) => write!(f, "prefix alphabet count allocation: {err}"),
            Self::PrefixDescriptorsBudget(err) => {
                write!(f, "prefix histogram descriptor budget: {err}")
            }
            Self::PrefixDescriptorsAllocation(err) => {
                write!(f, "prefix histogram descriptor allocation: {err}")
            }
            Self::PrefixToplevelBudget(err) => {
                write!(f, "prefix histogram top-level table budget: {err}")
            }
            Self::PrefixToplevelAllocation(err) => {
                write!(f, "prefix histogram top-level table allocation: {err}")
            }
            Self::PrefixSecondaryBudget(err) => write!(f, "prefix secondary table budget: {err}"),
            Self::PrefixSecondaryAllocation(err) => {
                write!(f, "prefix secondary table allocation: {err}")
            }
            Self::PrefixOrderedEntriesBudget(err) => {
                write!(f, "prefix ordered entry scratch budget: {err}")
            }
            Self::PrefixOrderedEntriesAllocation(err) => {
                write!(f, "prefix ordered entry scratch allocation: {err}")
            }
            Self::PrefixCodeLengthsBudget(err) => write!(f, "prefix code length scratch budget: {err}"),
            Self::PrefixCodeLengthsAllocation(err) => {
                write!(f, "prefix code length scratch allocation: {err}")
            }
            Self::PrefixGroupedSymbolsBudget(err) => {
                write!(f, "prefix symbol grouping scratch budget: {err}")
            }
            Self::PrefixGroupedSymbolsAllocation(err) => {
                write!(f, "prefix symbol grouping scratch allocation: {err}")
            }
            Self::DecoderCloneBudget(err) => write!(f, "entropy decoder clone budget: {err}"),
            Self::DecoderCloneAllocation(err) => write!(f, "entropy decoder clone allocation: {err}"),
            Self::PrefixSymbolTooLarge(size) => write!(f, "prefix code symbol too large ({size})"),
            Self::InvalidCluster(id) => write!(f, "invalid cluster ID {id}"),
            Self::ClusterMapBudget(err) => write!(f, "cluster map budget: {err}"),
            Self::ClusterMapAllocation(err) => write!(f, "cluster map allocation: {err}"),
            Self::ClusterHole {
                num_expected_clusters,
                num_actual_clusters,
            } => write!(
                f,
                "distribution cluster has a hole; expected {num_expected_clusters}, actual {num_actual_clusters}"
            ),
            Self::UnexpectedLz77Repeat => write!(
                f,
                "LZ77 repeat symbol encountered without decoding any symbols"
            ),
            Self::InvalidLz77Symbol => write!(f, "Invalid LZ77 symbol"),
        }
    }
}

impl From<jxl_bitstream::Error> for Error {
    fn from(err: jxl_bitstream::Error) -> Self {
        Self::Bitstream(err)
    }
}

impl Error {
    pub fn unexpected_eof(&self) -> bool {
        if let Error::Bitstream(e) = self {
            return e.unexpected_eof();
        }
        false
    }
}
