<?php
declare(strict_types=1);

// One of six quiet colours, always the same for the same person or team.
function tone(string $id): string
{
    return 'tone-' . (crc32('z' . $id) % 6);
}

function icon(string $name): string
{
    $paths = [
        'home' => 'M3 9.5 10 4l7 5.5V16a1 1 0 0 1-1 1h-3.5v-4.5h-5V17H4a1 1 0 0 1-1-1z',
        'my-tasks' => 'M4 5.5 5.5 7 8 4.5M4 13.5 5.5 15 8 12.5M11 6h6M11 14h6',
        'this-week' => 'M4 5.5h1.5M4 10h1.5M4 14.5h1.5M8.5 5.5H16M8.5 10H16M8.5 14.5H13',
        'projects' => 'M3 4h4v12H3zM8.5 4h4v8h-4zM14 4h3v5h-3z',
        'calendar' => 'M3.5 5h13v11.5h-13zM3.5 8.5h13M7 3v3.5M13 3v3.5',
        'activity' => 'M2.5 11H6l2.5-6.5 3.5 11 2.5-4.5h3',
        'people' => 'M7.5 9.5a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM2 16.5c0-3 2.5-5 5.5-5s5.5 2 5.5 5M13 4a3 3 0 0 1 0 5.500M15 12c1.8.6 3 2.3 3 4.5',
        'workload' => 'M3 16.5h14M5 13V9M10 13V4M15 13V7',
        'late' => 'M10 17a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM10 6.5V10l2.5 1.5',
        'comment' => 'M3.5 4.500h13v9H10l-3.5 3v-3h-3z',
        'arrow' => 'M4 10h11M11 5.5 15.5 10 11 14.5',
        'other' => 'M4 5h12v10H4zM4 9h12',
    ];
    return '<svg class="icon" viewBox="0 0 20 20" aria-hidden="true" focusable="false">'
        . '<path d="' . ($paths[$name] ?? $paths['other']) . '"/>'
        . '</svg>';
}

function avatar(string $id, string $name, string $size = ''): string
{
    $words = preg_split('/\s+/', trim($name)) ?: [''];
    $letters = mb_substr($words[0], 0, 1) . (count($words) > 1 ? mb_substr(end($words), 0, 1) : '');
    return '<span class="avatar ' . tone($id) . ($size ? ' ' . $size : '') . '" aria-hidden="true">' . h($letters) . '</span>';
}

function team_chip(array $team): string
{
    return '<span class="team-chip ' . tone($team['id']) . '">' . h($team['name']) . '</span>';
}

function navigation(array $pages, ?Workspace $space, string $current): void
{
    echo '<nav aria-label="Main">';
    echo '<ul class="menu">';
    foreach ($pages as $name => $page) {
        if ($page['menu'] === null || ($space && !array_intersect($space->roles(), $page['roles']))) { continue; }
        echo '<li>';
        echo '<a href="/' . ($name === 'home' ? '' : h($name)) . '"' . ($name === $current ? ' aria-current="page"' : '') . '>';
        echo icon($name) . h($page['menu']);
        echo '</a>';
        echo '</li>';
    }
    echo '</ul>';
    if ($space) {
        echo '<h2 class="menu-title">Your teams</h2>';
        echo '<ul class="menu">';
        foreach ($space->teams() as $id => $team) {
            $here = $current === 'team' && query_word('id') === $id;
            echo '<li>';
            echo '<a href="/team?id=' . h($id) . '"' . ($here ? ' aria-current="page"' : '') . '>';
            echo '<span class="dot ' . tone($id) . '" aria-hidden="true"></span>' . h($team['name']);
            echo '</a>';
            echo '</li>';
        }
        echo '</ul>';
    }
    echo '</nav>';
}

function layout(string $title, ?Workspace $space, array $pages, string $current, string $content, bool $error = false): void
{
    echo '<!doctype html>';
    echo '<html lang="en">';
    echo '<head>';
    echo '<meta charset="utf-8">';
    echo '<meta name="viewport" content="width=device-width, initial-scale=1">';
    echo '<title>' . ($error ? 'Error: ' : '') . h($title) . ' · Tidewater</title>';
    echo '<link rel="stylesheet" href="/app.css">';
    echo '</head>';
    echo '<body>';
    echo '<a class="skip" href="#main">Skip to content</a>';
    echo '<div class="shell">';
    echo '<header class="side">';
    echo '<a class="brand" href="/">';
    echo '<svg class="brand-mark" viewBox="0 0 32 32" aria-hidden="true" focusable="false">';
    echo '<path d="M3 13c4.3 0 4.3-4 8.7-4s4.3 4 8.6 4 4.4-4 8.7-4M3 22c4.3 0 4.3-4 8.7-4s4.3 4 8.6 4 4.4-4 8.7-4"/>';
    echo '</svg>';
    echo '<span>Tidewater</span>';
    echo '</a>';
    navigation($pages, $space, $current);
    if ($space) {
        echo '<div class="identity">';
        echo avatar($space->id, $space->me['person']['name']);
        echo '<div>';
        echo '<strong>' . h($space->me['person']['name']) . '</strong>';
        echo '<span>' . h($space->me['person']['title']) . '</span>';
        echo '</div>';
        echo '</div>';
    }
    echo '</header>';
    echo '<main id="main" tabindex="-1">' . $content . '</main>';
    echo '</div>';
    echo '</body>';
    echo '</html>';
}
