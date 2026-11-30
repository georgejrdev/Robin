# INSTRUCTIONS FOR LICENSING

## SCOPE
These rules apply to every project that receives this pack and to every file that declares or mentions a license.

## DEFAULT LICENSE
- Every project uses the GNU Affero General Public License v3.0 or later: SPDX `AGPL-3.0-or-later`.
- The "or later" choice is declared by the notice and by the metadata, not by the license text: the text is the same for `-only` and `-or-later`.
- The copyright holder is `George da Silva de Oliveira Júnior`, with the year of first publication: `Copyright (C) 2026 George da Silva de Oliveira Júnior`. Do not update the year mechanically.

## THE LICENSE FILE
- `LICENSE` at the repository root is a literal copy of the pack template at `core/LICENSE.md` (in an installed repository, `.ai-instructions/core/LICENSE.md`).
- Copy it byte for byte. Do not add a header, a project name, a second copyright line, or an appendix.
- Do not create `LICENSE.md`, `COPYING`, or a second license file. One file, one name: `LICENSE`.
- When a dependency brings another license, it stays in its own directory or manifest; it never replaces the project license.

## THE NOTICE
- The root `README.md` has a License section in English:
  ```markdown
  ## License

  This project is licensed under the GNU Affero General Public License v3.0 or later. See [LICENSE](LICENSE).
  ```
- `docs/human_guide/en/README.md` and `docs/human_guide/pt-BR/README.md` carry the same section, translated, with the license name and the link unchanged. The translation of the license name follows the official GNU translation when it exists.
- A project with a public page or package description repeats the same sentence there.

## METADATA
- Declare the SPDX identifier in the project manifest:
  ```xml
  <licenses>
    <license>
      <name>GNU Affero General Public License v3.0 or later</name>
      <url>https://www.gnu.org/licenses/agpl-3.0.html</url>
      <distribution>repo</distribution>
    </license>
  </licenses>
  ```
  ```json
  { "license": "AGPL-3.0-or-later" }
  ```
  ```toml
  license = "AGPL-3.0-or-later"
  ```
- Go has no manifest field: `LICENSE` plus the README section is the declaration.
- Do not use a license identifier that disagrees with the `LICENSE` file.

## WHAT IS FORBIDDEN
- No SPDX header in each source file. The declaration lives in `LICENSE`, the README, and the manifest.
- No license change, no dual license, and no exception without explicit approval: changing the license is a contract change (see `core/change-control.md`).
- No license text copied from a blog, a template site, or a model's memory. The template in the pack is the only source.

## DEFINITION OF DONE (LICENSING)
- [ ] `LICENSE` exists at the root and matches the pack template exactly.
- [ ] The root README has the License section in English.
- [ ] `docs/human_guide/en` and `docs/human_guide/pt-BR` have the translated section with the same link.
- [ ] The manifest declares `AGPL-3.0-or-later`.
- [ ] No per-file license header was added.

## WHAT NOT TO DO
- Do not edit the license text to add the project name.
- Do not create a license file in a subdirectory.
- Do not declare a license in the manifest and another in the README.
- Do not change the license without the recorded approval.
