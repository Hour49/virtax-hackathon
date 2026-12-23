<?php
/** The answer of the data service, or a page that says it failed. */
function data(string $path): array
{
    $request = curl_init(getenv('DATA') . $path);
    curl_setopt_array($request, [
        CURLOPT_RETURNTRANSFER => true, CURLOPT_TIMEOUT => 5,
        CURLOPT_FORBID_REUSE => true, CURLOPT_FAILONERROR => true,
    ]);
    $answer = curl_exec($request);
    if ($answer === false) {
        http_response_code(502);
        exit('no data: ' . h(curl_error($request)) . "\n");
    }
    return json_decode($answer, true, flags: JSON_THROW_ON_ERROR);
}
