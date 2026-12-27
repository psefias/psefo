// SPDX-License-Identifier: MIT
pragma solidity >=0.8.24;

/// Prototype, to be thrown away. Not reviewed: do not deploy it to a public network.
/// Keeps the print of each published edition of a book, and says whether a part is in it.
/// The print is the root of an RFC 6962 tree over SHA-256, the same tree as the ledger of Psefo.
contract Editions {
    struct Revision {
        bytes32 root;
        uint64 size;
        uint64 time;
        string reason;
    }

    address public immutable publisher;
    mapping(bytes32 => Revision[]) private kept;

    event Published(string book, uint32 number, uint32 revision, bytes32 root, uint64 size, string reason);

    error NotThePublisher();
    error NotAPublishedEdition();
    error ACorrectionNeedsAReason();
    error AFirstRevisionHasNoReason();
    error NoSuchRevision();

    constructor() {
        publisher = msg.sender;
    }

    /// Adds an edition, or a correction of it when it is already here. Nothing is ever replaced.
    /// The first part of the tree must say, for this very book, number and revision, that the edition is published.
    function publish(string calldata book, uint32 number, bytes32 root, uint64 size, bytes32[] calldata proof, string calldata reason)
        external
    {
        if (msg.sender != publisher) revert NotThePublisher();
        Revision[] storage all = kept[key(book, number)];
        uint32 revision = uint32(all.length);
        if (revision == 0 && bytes(reason).length != 0) revert AFirstRevisionHasNoReason();
        if (revision != 0 && bytes(reason).length == 0) revert ACorrectionNeedsAReason();
        bytes memory says = abi.encodePacked("psefo-edition/1", bytes1(0), "published", bytes1(0), number, revision, book);
        if (!included(leaf(says), 0, size, proof, root)) revert NotAPublishedEdition();
        all.push(Revision(root, size, uint64(block.timestamp), reason));
        emit Published(book, number, revision, root, size, reason);
    }

    function revisions(string calldata book, uint32 number) external view returns (uint256) {
        return kept[key(book, number)].length;
    }

    function edition(string calldata book, uint32 number, uint32 revision) public view returns (Revision memory) {
        Revision[] storage all = kept[key(book, number)];
        if (revision >= all.length) revert NoSuchRevision();
        return all[revision];
    }

    /// Whether a part, written exactly like this, is in that revision of the edition.
    function contains(string calldata book, uint32 number, uint32 revision, bytes calldata part, uint64 index, bytes32[] calldata proof)
        external
        view
        returns (bool)
    {
        Revision memory r = edition(book, number, revision);
        return included(leaf(part), index, r.size, proof, r.root);
    }

    function key(string calldata book, uint32 number) private pure returns (bytes32) {
        return keccak256(abi.encode(book, number));
    }

    function leaf(bytes memory part) private pure returns (bytes32) {
        return sha256(abi.encodePacked(bytes1(0), part));
    }

    function node(bytes32 left, bytes32 right) private pure returns (bytes32) {
        return sha256(abi.encodePacked(bytes1(uint8(1)), left, right));
    }

    /// RFC 9162, 2.1.3.2.
    function included(bytes32 r, uint64 index, uint64 size, bytes32[] calldata proof, bytes32 root) private pure returns (bool) {
        if (index >= size) return false;
        uint64 last = size - 1;
        for (uint256 i = 0; i < proof.length; i++) {
            if (last == 0) return false;
            if (index & 1 == 1 || index == last) {
                r = node(proof[i], r);
                while (index & 1 == 0 && index != 0) {
                    index >>= 1;
                    last >>= 1;
                }
            } else {
                r = node(r, proof[i]);
            }
            index >>= 1;
            last >>= 1;
        }
        return last == 0 && r == root;
    }
}
