The change was applied, and then the check failed. This is the first step that failed, with the last page that it saw:

{{failure}}

The reasons mean: `not_found`: nothing on the page fits. `ambiguous_target`: two or more things fit. `expectation_failed`: it is there, but it says something else than it should. `invalid_field_value`: the field doesn't take this value. `record_not_found`: no record with this key is saved. `request_failed`: no page came back.
