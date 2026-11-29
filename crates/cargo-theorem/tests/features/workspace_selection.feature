Feature: Workspace and package selection
  Cargo projects are resolved through cargo metadata into an ordered,
  bounded package selection.

  Scenario: Virtual workspace defaults follow default-members
    Given the virtual workspace fixture
    When packages are resolved from the workspace root without selectors
    Then the selected packages are "app, foo"

  Scenario: An explicit member manifest anchors the default selection
    Given the virtual workspace fixture
    When packages are resolved from an unrelated directory with manifest "foo_bar/Cargo.toml"
    Then the explicit manifest selects "foo_bar"
    And the workspace root is the fixture root

  Scenario: Excluded members never appear in a workspace selection
    Given the virtual workspace fixture
    When packages are resolved with "--workspace --exclude foo-bar --exclude app"
    Then the selected packages are "foo, foo_bar"

  Scenario: A name shared with a non-member selects only the member
    Given the virtual workspace fixture
    When packages are resolved with "--package foo"
    Then the selected packages are "foo"
    And the selected package "foo" has version "0.1.0"

  Scenario: Hyphen and underscore names are distinct
    Given the virtual workspace fixture
    When packages are resolved with "--package foo_bar"
    Then the selected packages are "foo_bar"

  Scenario: Unknown packages enumerate the valid identifiers
    Given the virtual workspace fixture
    When packages are resolved with "--package fop"
    Then resolution fails with code "package.unknown" and class "usage"
    And the valid values are "app, foo, foo-bar, foo_bar"
    And the suggestions are "foo"

  Scenario: A single-target command rejects several default members
    Given the virtual workspace fixture
    When exactly one package is required from the workspace root without selectors
    Then resolution fails with code "selection.ambiguous" and class "usage"
    And the valid values are "app, foo"

  Scenario: Resolution leaves the project unchanged
    Given the virtual workspace fixture
    When packages are resolved with "--workspace"
    Then the selected packages are "app, foo, foo-bar, foo_bar"
    And the fixture file tree is unchanged
    And no "Cargo.lock" file exists in the fixture
