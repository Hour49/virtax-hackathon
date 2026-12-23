<?php
function h(string|int $text): string
{
    return htmlspecialchars((string) $text, ENT_QUOTES | ENT_SUBSTITUTE, 'UTF-8');
}

function table(string $caption, array $columns, array $rows): string
{
    $html = '<table><caption>' . h($caption) . '</caption><tr>';
    foreach ($columns as $column) {
        $html .= '<th scope="col">' . h($column) . '</th>';
    }
    $html .= '</tr>';
    foreach ($rows as $id => $row) {
        $html .= '<tr id="' . h($id) . '"><td>' . implode('</td><td>', array_map(h(...), $row)) . '</td></tr>';
    }
    return $html . '</table>';
}

function layout(string $title, string $body): void
{
    $me = data('/v1/me');
    echo '<!doctype html><html lang="en"><head><meta charset="utf-8"><title>', h($title), '</title></head><body><nav>';
    foreach (glob(__DIR__ . '/../pages/*.php') as $file) {
        $name = basename($file, '.php');
        echo '<a href="/', h($name), '">', h(ucfirst($name)), '</a> ';
    }
    echo '</nav><main><h1>', h($title), '</h1><p>', h($me['name']), ', ', h($me['now']), '</p>', $body, '</main></body></html>';
}
