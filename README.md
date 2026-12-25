# sas-ui

Shared UI helpers and theming for my Salt and Sanctuary tools.

The crate is split into `theme` (theme model and editor), `color` (color parsing and picker widgets), `grid` (the shared tile grid, selection and scroll helpers) and `updates` (the changelog popup, the check for a newer version and installing it). Everything that goes online needs the `updates` feature. Theme and color items are also re-exported at the crate root.
