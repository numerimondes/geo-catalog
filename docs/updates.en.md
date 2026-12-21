# In-app catalogue updates (planned)

The Geo Catalog page in the TBR admin should show its installed tag and
indicate when a newer supported GitHub tag is available. Detection can run
asynchronously and does not install anything. Unreachable GitHub or malformed
metadata should leave the installed version visible and usable.

The update action should be admin-only. The backend should pin the chosen tag
to a commit, verify its manifest against a trusted signature or an independently
approved digest, and download the required artifacts to staging. Verify hashes,
sizes, schemas, row counts, and relationships before activation. An unsigned
digest from the same download does not establish authenticity.

Allow just one installation at a time. Swap in the fully validated snapshot
atomically, keep the previous snapshot for a rollback, and leave readers on the
active version during download and validation. Show the result and failure cause
in the admin. An invalid tag, interrupted transfer, or failed verification must
not replace the installed catalogue.
