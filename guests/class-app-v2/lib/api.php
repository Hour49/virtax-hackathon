<?php
declare(strict_types=1);

// Only this exception type contains text intended for the person using the page.
class PageError extends RuntimeException
{
    public function __construct(string $message, public readonly int $status)
    {
        parent::__construct($message);
    }
}

final class DataFailure extends PageError
{
    public function __construct(public readonly bool $refused, public readonly bool $saving)
    {
        parent::__construct($refused
            ? 'The data service refused this request. Reopen the page and check your access.'
            : ($saving
                ? 'We could not confirm whether your changes were saved. Check the page before sending again.'
                : 'We could not load your information. Please try opening this page again.'), $refused ? 403 : 502);
    }
}

final class DataApi
{
    private int $step = 0;

    public function call(string $method, string $path, ?array $body = null): array
    {
        $saving = $method !== 'GET';
        $pass = $_SERVER['HTTP_X_APP_PASS'] ?? '';
        if ($pass === '' || strlen($pass) > 4096 || preg_match('/[^\x21-\x7e]/', $pass)) {
            throw new DataFailure(true, $saving);
        }
        $headers = ['Accept: application/json', 'Connection: close', 'X-App-Pass: ' . $pass];
        if ($saving) {
            $form = $_SERVER['HTTP_X_APP_FORM_ID'] ?? '';
            if (($_SERVER['REQUEST_METHOD'] ?? '') !== 'POST' || !preg_match('/\A[0-9a-f]{32}\z/', $form) || ++$this->step > 1000) {
                throw new DataFailure(true, true);
            }
            $headers[] = 'X-App-Form-Id: ' . $form;
            $headers[] = 'X-App-Step: ' . $this->step;
        }
        $options = ['method' => $method, 'timeout' => 4, 'ignore_errors' => true,
            'follow_location' => 0, 'max_redirects' => 0, 'protocol_version' => 1.1];
        if ($body !== null) {
            $headers[] = 'Content-Type: application/json; charset=utf-8';
            $options['content'] = json_encode($body, JSON_THROW_ON_ERROR | JSON_UNESCAPED_UNICODE);
        }
        $options['header'] = implode("\r\n", $headers);
        $base = rtrim(getenv('APP_DATA_URL') ?: 'http://127.0.0.1:9000', '/');
        // A fresh, nonpersistent connection for every call. Never follow data redirects.
        $stream = @fopen($base . $path, 'rb', false, stream_context_create(['http' => $options]));
        if ($stream === false) {
            throw new DataFailure(false, $saving);
        }
        $metadata = stream_get_meta_data($stream);
        $raw = stream_get_contents($stream, 5 * 1024 * 1024 + 1);
        fclose($stream);
        $status = 0;
        $json = false;
        foreach ($metadata['wrapper_data'] ?? [] as $header) {
            if (preg_match('/^HTTP\/\S+ (\d{3})/', $header, $match)) {
                $status = (int) $match[1];
            }
            if (preg_match('/^Content-Type:\s*application\/json(?:\s*;|\s*$)/i', $header)) {
                $json = true;
            }
        }
        if ($status === 403) {
            throw new DataFailure(true, $saving);
        }
        $expected = match ($method) { 'POST' => 201, 'DELETE' => 204, default => 200 };
        if ($status !== $expected || $raw === false || strlen($raw) > 5 * 1024 * 1024) {
            throw new DataFailure(false, $saving);
        }
        if ($expected === 204) {
            if ($raw !== '') { throw new DataFailure(false, true); }
            return [];
        }
        if (!$json) {
            throw new DataFailure(false, $saving);
        }
        try {
            $wire = json_decode($raw, false, 64, JSON_THROW_ON_ERROR);
            if (!$wire instanceof stdClass) { throw new DataFailure(false, $saving); }
            foreach (['items', 'classes', 'children', 'contacts'] as $list) {
                if (property_exists($wire, $list) && !is_array($wire->$list)) {
                    throw new DataFailure(false, $saving);
                }
            }
            $result = json_decode($raw, true, 64, JSON_THROW_ON_ERROR);
        } catch (JsonException) {
            throw new DataFailure(false, $saving);
        }
        if (!is_array($result)) {
            throw new DataFailure(false, $saving);
        }
        if ($method === 'POST') {
            $this->checkRecord(substr($path, 4), $result, true);
        }
        return $result;
    }

    public function me(): array
    {
        $me = $this->call('GET', '/v2/me');
        if (!isset($me['person']['id'], $me['person']['name'], $me['person']['role'], $me['now'])
            || !in_array($me['person']['role'], ['pupil', 'teacher', 'parent'], true)
            || !valid_timestamp($me['now'])) {
            throw new DataFailure(false, false);
        }
        foreach (['classes', 'children', 'contacts'] as $key) {
            if (!isset($me[$key]) || !is_array($me[$key]) || !array_is_list($me[$key])) {
                throw new DataFailure(false, false);
            }
        }
        return $me;
    }

    private function items(string $resource, array $query = []): array
    {
        $result = $this->call('GET', '/v2/' . $resource . ($query ? '?' . http_build_query($query) : ''));
        if (!isset($result['items']) || !is_array($result['items']) || !array_is_list($result['items']) || count($result['items']) > 1000) {
            throw new DataFailure(false, false);
        }
        foreach ($result['items'] as $row) {
            $this->checkRecord($resource, $row, false);
        }
        return $result['items'];
    }

    private function checkRecord(string $resource, mixed $row, bool $saving): void
    {
        $fields = [
            'assignments' => ['id', 'class', 'title', 'instructions', 'due_at', 'created_by', 'created_at'],
            'submissions' => ['id', 'assignment', 'pupil', 'work', 'submitted_at'],
            'messages' => ['id', 'from', 'to', 'about_pupil', 'text', 'sent_at', 'teacher_only'],
        ];
        if (!isset($fields[$resource]) || !is_array($row) || array_diff($fields[$resource], array_keys($row))
            || array_diff(array_keys($row), $fields[$resource])) {
            throw new DataFailure(false, $saving);
        }
        foreach ($row as $key => $value) {
            if (in_array($key, ['id', 'assignment'], true)) {
                $valid = is_int($value) && $value > 0 && $value <= 9007199254740991;
            } elseif ($key === 'teacher_only') {
                $valid = is_bool($value);
            } elseif (in_array($key, ['due_at', 'created_at', 'submitted_at', 'sent_at'], true)) {
                $valid = valid_timestamp($value);
            } else {
                $valid = is_string($value) && $value !== '';
            }
            if (!$valid) { throw new DataFailure(false, $saving); }
        }
    }

    private function extraPath(string $family, string $key): string
    {
        return '/v2/extras/' . rawurlencode($family) . '/' . rawurlencode($key);
    }

    public function extra(string $family, string $key): array
    {
        $result = $this->call('GET', $this->extraPath($family, $key));
        $found = $result['found'] ?? null;
        $keys = $found === true ? ['found', 'value'] : ['found'];
        if (!is_bool($found) || array_diff($keys, array_keys($result)) || array_diff(array_keys($result), $keys)) {
            throw new DataFailure(false, false);
        }
        return $result;
    }

    public function saveExtra(string $family, string $key, mixed $value): array
    {
        $result = $this->call('PUT', $this->extraPath($family, $key), ['value' => $value]);
        if (array_keys($result) !== ['value']) { throw new DataFailure(false, true); }
        return $result;
    }

    public function deleteExtra(string $family, string $key): void
    {
        $this->call('DELETE', $this->extraPath($family, $key));
    }

    public function assignments(array $query = []): array { return $this->items('assignments', $query); }
    public function submissions(array $query = []): array { return $this->items('submissions', $query); }
    public function messages(): array { return $this->items('messages'); }
    public function setAssignment(array $body): array { return $this->call('POST', '/v2/assignments', $body); }
    public function handIn(array $body): array { return $this->call('POST', '/v2/submissions', $body); }
    public function sendMessage(array $body): array { return $this->call('POST', '/v2/messages', $body); }
}
