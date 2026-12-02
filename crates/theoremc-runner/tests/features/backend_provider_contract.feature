Feature: Backend provider contract
  Providers expose every backend capability through injected ports only.

  Background:
    Given a fake backend registered as "fake"
    And a scripted command runner
    And an injected environment with "FAKE_HOME" set to "/opt/fake"

  Scenario: A fake provider exercises every capability without process-global state
    When the caller exercises each capability in order
    Then each capability produces the expected outcome:
      | capability       | outcome                    | recorded command   |
      | discover         | installation at /opt/fake  | /opt/fake/bin/fake |
      | resolve          | release 1.2.3              |                    |
      | plan_install     | download, extract, normalize |                  |
      | check            | healthy, toolchain missing | /opt/fake/bin/fake |
      | plan_preparation | toolchain step             |                    |
      | plan_run         | proof-file command         |                    |
      | parse_run        | one target proved          |                    |
      | plan_replay      | playback command           |                    |
      | parse_replay     | playback artefact          |                    |
    And every recorded command uses an absolute program and the injected environment

  Scenario: Independent providers do not share state
    Given a second fake backend with "FAKE_HOME" set to "/srv/other"
    When both providers discover their installations concurrently
    Then each installation reports its own home directory

  Scenario: Discovery reports a missing installation
    Given the scripted runner cannot start the discovery probe
    When the caller discovers the installation
    Then discovery fails with error code "backend.not_installed"

  Scenario: A run that exceeds its deadline is reported as undetermined
    Given the scripted runner reports that the run exceeded its deadline
    When the caller interprets the runner failure
    Then every requested target is "undetermined" with reason "timed_out"

  Scenario: A command with a missing protected input is rejected before any process is created
    Given a run plan that declares the protected input "token"
    And a protected input channel without "token"
    When the caller submits the command
    Then the runner rejects it with fault "missing" naming "token"
    And the scripted runner recorded no execution

  Scenario: Replay is unavailable for a provider without replay capability
    Given a fake backend registered as "no-replay" without replay capability
    When the caller asks for the replay capability
    Then no replay capability is available
    And the descriptor does not declare replay