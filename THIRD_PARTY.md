# Third-party materials

## Kernel

The workspace pulls the published Rust crates [vcad-kernel-drafting](https://crates.io/crates/vcad-kernel-drafting/0.10.0) and [vcad-kernel-tessellate](https://crates.io/crates/vcad-kernel-tessellate/0.10.0) at 0.10.0 from crates.io. See [Cargo.lock](Cargo.lock) for the exact dependency graph. No upstream checkout is included.

The package manifests declare MIT. The source repository at the commits recorded by the [drafting crate](https://github.com/muni-works/vcad/blob/7ca36abb1bb7e96ce6e12a8c20b97858d42e43ac/LICENSE) and the [tessellation crate](https://github.com/muni-works/vcad/blob/ffef4173855c2768fb859eaec3d23936fe92dca3/LICENSE) includes a license file headed Apache-2.0 and a [notice](https://github.com/muni-works/vcad/blob/7ca36abb1bb7e96ce6e12a8c20b97858d42e43ac/NOTICE). The upstream text differs from the [canonical Apache-2.0 text](https://www.apache.org/licenses/LICENSE-2.0.txt), including sections 6 and 9. We preserve the upstream attribution in [NOTICE](NOTICE). The root LICENSE applies to this project’s code. This discrepancy should be checked with upstream before redistributing compiled dependencies. Version 0.3.0 distributes project sources and synthetic examples. The Mac packaging script is for local builds.

Other Rust dependencies retain their respective licenses. Run `cargo metadata --locked --format-version 1` to inspect package source and license metadata.

## Font

[Draft Sans JP Regular](assets/fonts/DraftSansJP-Regular.ttf) is based on [BIZ UDGothic Regular](https://github.com/google/fonts/tree/main/ofl/bizudgothic) by the BIZ UDGothic Project Authors, original Git blob `dd215603417e88b118d9e69fc1296e50bc764d34`. This modified font is distributed under the [SIL Open Font License 1.1](assets/fonts/OFL.txt). The changes rename the family and add original outlines for the vertical double arrow, depth arrow, diameter and counterbore symbols (U+2195, U+21A7, U+2300, U+2334). The application embeds a subset of this font in PDFs by default. DXF viewers may need the TTF installed separately.

## Technical references

The [drawing profile](standards/README.md) documents the editions used for the project. JIS documents, figures and third-party CAD models are not bundled. This is an independent project. No affiliation with a standards body or the vcad maintainers is implied.
