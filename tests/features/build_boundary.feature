Feature: Stable build-script boundary and direct suite generation
  Theorem adopters call one build-script function, and tools call a fallible
  service; both must produce the same generated suite and Cargo directives.

  Scenario Outline: The build script and direct generation agree
    Given the shared build corpus case "<case>"
    When Cargo builds the case through the theoremc-build boundary
    Then the generated suite equals the direct API's suite byte for byte
    And the recorded build-script directives equal the direct API's directives

    Examples:
      | case            |
      | no_theorem_root |
      | mixed_tree      |

  Scenario: An adopter crate compiles theorems through the facade call
    Given an adopter crate whose build script calls theoremc::build::emit_suite_from_env_or_exit
    And the crate has one theorem file
    When Cargo builds the adopter crate
    Then the build succeeds and the theorem suite is compiled

  Scenario: A misconfigured theorem root fails with a stable diagnostic
    Given the shared build corpus case "theorem_root_is_file"
    When Cargo builds the case through the theoremc-build boundary
    Then the build fails
    And the build log shows the diagnostic code "build.theorem_root_not_directory"
