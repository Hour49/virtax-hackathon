<?php
return ['title' => 'Missing work', 'body' => function (): string {
    $count = [];
    foreach (data('/v1/assignments') as $one) {
        foreach ($one['missing'] as $person) {
            $count[$person] = ($count[$person] ?? 0) + 1;
        }
    }
    arsort($count);
    $rows = [];
    foreach ($count as $person => $missing) {
        $rows['person-' . strtolower($person)] = [$person, $missing];
    }
    return table('Missing work for each person', ['Person', 'Missing'], $rows);
}];
