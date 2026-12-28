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
            ? 'You can’t do this here. Reopen the page and check your role in the team.'
            : ($saving
                ? 'We could not confirm whether this was saved. Look at the page before you send it again.'
                : 'We could not load this. Please try opening the page again.'), $refused ? 403 : 502);
    }
}

// The row has another value by now than the one this person saw.
final class ChangedMeanwhile extends PageError
{
    public function __construct()
    {
        parent::__construct('Somebody else changed this a moment ago. This is how it is now.', 409);
    }
}

final class DataApi
{
    private const array SHAPES = [
        'people.list' => ['id' => 'number', 'team' => 'word', 'person' => 'person', 'role' => 'word'],
        'projects.list' => ['id' => 'number', 'team' => 'word', 'name' => 'text', 'summary' => 'text', 'created_by' => 'word', 'created_at' => 'time'],
        'tasks.list' => ['id' => 'number', 'team' => 'word', 'project' => 'number', 'title' => 'text', 'details' => 'text', 'state' => 'word',
            'priority' => 'word', 'assignee' => '?word', 'due' => '?day', 'created_by' => 'word', 'created_at' => 'time',
            'changed_by' => 'word', 'changed_at' => 'time'],
        'comments.list' => ['id' => 'number', 'team' => 'word', 'task' => 'number', 'author' => 'word', 'text' => 'text', 'created_at' => 'time'],
        'dates.list' => ['id' => 'number', 'team' => 'word', 'title' => 'text', 'day' => 'day', 'kind' => 'word',
            'created_by' => 'word', 'created_at' => 'time'],
        'activity.list' => ['id' => 'number', 'team' => 'word', 'task' => 'number', 'person' => 'word', 'what' => 'word', 'to' => '?word', 'at' => 'time'],
    ];
    private int $step = 0;

    private function call(string $method, string $path, ?array $body = null): array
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
        // A fresh connection for every call. Never follow a redirect of the data service.
        $stream = @fopen($base . $path, 'rb', false, stream_context_create(['http' => $options]));
        if ($stream === false) { throw new DataFailure(false, $saving); }
        $metadata = stream_get_meta_data($stream);
        $raw = stream_get_contents($stream, 5 * 1024 * 1024 + 1);
        fclose($stream);
        $status = 0;
        foreach ($metadata['wrapper_data'] ?? [] as $header) {
            if (preg_match('/^HTTP\/\S+ (\d{3})/', $header, $match)) { $status = (int) $match[1]; }
        }
        if ($status === 403) { throw new DataFailure(true, $saving); }
        if ($status === 409 && $saving) { throw new ChangedMeanwhile(); }
        if ($status === 204 && $method === 'DELETE') { return []; }
        if (!in_array($status, $method === 'POST' ? [200, 201] : [200], true) || $raw === false || strlen($raw) > 5 * 1024 * 1024) {
            throw new DataFailure(false, $saving);
        }
        try {
            // {"items": {}} is a wrong answer and no empty list. With arrays alone both would look the same.
            $wire = json_decode($raw, false, 64, JSON_THROW_ON_ERROR);
            if (isset($wire->items) && !is_array($wire->items)) { throw new DataFailure(false, $saving); }
            $result = json_decode($raw, true, 64, JSON_THROW_ON_ERROR);
        } catch (JsonException) {
            throw new DataFailure(false, $saving);
        }
        if (!is_array($result)) { throw new DataFailure(false, $saving); }
        return $result;
    }

    public function me(): array
    {
        $me = $this->call('GET', '/v1/me.get');
        $good = isset($me['person']['id'], $me['person']['name'], $me['person']['title'], $me['now'], $me['groups'])
            && valid_timestamp($me['now']) && is_array($me['groups']) && array_is_list($me['groups']);
        foreach ($good ? $me['groups'] : [] as $team) {
            $good = $good && isset($team['id'], $team['name'], $team['purpose'], $team['role']);
        }
        if (!$good) { throw new DataFailure(false, false); }
        return $me;
    }

    // The rows this person may see, for example items('tasks.list', ['project' => 3]). An empty list is a real answer.
    public function items(string $read, array $filters = []): array
    {
        $result = $this->call('GET', '/v1/' . $read . ($filters ? '?' . http_build_query($filters) : ''));
        $items = $result['items'] ?? null;
        if (!is_array($items) || !array_is_list($items)) { throw new DataFailure(false, false); }
        foreach ($items as $row) {
            foreach (self::SHAPES[$read] as $field => $type) {
                if (!is_array($row) || !array_key_exists($field, $row) || !self::fits($type, $row[$field])) {
                    throw new DataFailure(false, false);
                }
            }
        }
        return $items;
    }

    private static function fits(string $type, mixed $value): bool
    {
        if ($type[0] === '?') { return $value === null || self::fits(substr($type, 1), $value); }
        return match ($type) {
            'number' => is_int($value) && $value > 0,
            'person' => isset($value['id'], $value['name'], $value['title']),
            'time' => valid_timestamp($value),
            'day' => valid_day($value),
            'word' => is_string($value) && $value !== '',
            'text' => is_string($value),
        };
    }

    // One save, for example save('comments.create', ['task' => 3, 'text' => 'Yes.']). It gives back the saved row.
    public function save(string $write, array $body): array
    {
        return $this->call('POST', '/v1/' . $write, $body);
    }

    private function extraPath(string $family, string $key): string
    {
        return '/v1/extras/' . rawurlencode($family) . '/' . rawurlencode($key);
    }

    // Small records of this person alone. Without one, found is false and there is no value.
    public function extra(string $family, string $key): array
    {
        $result = $this->call('GET', $this->extraPath($family, $key));
        if (!is_bool($result['found'] ?? null) || $result['found'] !== array_key_exists('value', $result)) {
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
}
