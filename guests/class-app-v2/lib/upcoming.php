<?php
declare(strict_types=1);
require_once __DIR__ . '/page-error.php';

function upcoming_assignments(array $assignments, string $now): array
{
    $future = array_values(array_filter($assignments, fn(array $assignment): bool => $assignment['due_at'] >= $now));
    usort($future, fn(array $a, array $b): int => [$a['due_at'], $a['id']] <=> [$b['due_at'], $b['id']]);
    return $future;
}
