# Product references

The following upstream projects informed interaction and validation decisions. DropKit implements the behaviors independently. No source, icons or branding from the referenced applications were imported.

| Reference | Upstream terms reviewed | DropKit behavior |
| --- | --- | --- |
| [PowerToys](https://github.com/microsoft/PowerToys) and [PowerRename](https://learn.microsoft.com/windows/powertoys/powerrename) | [MIT](https://github.com/microsoft/PowerToys/blob/main/LICENSE) | Live rename mappings, numbering, regex replacement and visible conflicts. Changes default to copies. |
| [fclones](https://github.com/pkolaczk/fclones) | MIT in the README | Group by size, read ends, hash full candidates, then compare all bytes before grouping. |
| [PDF Arranger](https://github.com/pdfarranger/pdfarranger) | [GPLv3](https://github.com/pdfarranger/pdfarranger/blob/main/COPYING) | Arrange page numbers and input order. Use lopdf for new output files. No code sharing. |
| [HandBrake](https://github.com/HandBrake/HandBrake) | [GPLv2](https://github.com/HandBrake/HandBrake/blob/master/LICENSE) | Separate simple conversion settings from codec-specific controls. No linking or bundling. |

Actual libraries and resolved versions are separately tracked in the dependency inventory.
