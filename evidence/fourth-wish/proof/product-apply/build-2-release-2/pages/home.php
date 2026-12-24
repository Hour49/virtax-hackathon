<?php
declare(strict_types=1);

$handler = static function (DataApi $api, array $me): string
{
    if ($_SERVER['REQUEST_METHOD'] !== 'GET') {
        throw new PageError('Open this page using a link.', 405);
    }
    $assignments = $api->assignments();
    $messages = $api->messages();
    $role = $me['person']['role'];
    echo '<p class="eyebrow">' . h(ucfirst($role)) . ' home</p>'
        . '<h1>Hello, ' . h($me['person']['name']) . '.</h1>';
    if ($role === 'pupil') {
        $handedIn = array_column($api->submissions(), 'assignment');
        $done = count(array_filter($assignments, fn(array $a): bool => in_array($a['id'], $handedIn, true)));
        $total = count($assignments);
        echo '<p class="notice">You have handed in ' . $done . ' of your ' . $total . ($total === 1 ? ' task' : ' tasks') . '.</p>';
    }
    $intro = ['pupil' => 'A little progress, every school day. Find your work and keep in touch.',
        'teacher' => 'A clear view of your classes. Set work, follow hand-ins and keep in touch.',
        'parent' => 'Stay close to your child’s school day. Find their work and conversations here.'];
    echo '<p class="lead">' . h($intro[$role]) . '</p>'
        . '<p class="muted">School time: ' . h(when($me['now'])) . '</p>';
    echo '<section class="welcome">'
        . '<p class="eyebrow">YOUR NEXT STEP</p>'
        . '<h2>' . ($role === 'teacher' ? 'Make room for learning.' : 'Everything in one place.') . '</h2>'
        . '<p>';
    echo ['pupil' => 'Open an assignment to read the instructions and hand in your work.',
        'teacher' => 'Create an assignment for your class, then see who has handed it in.',
        'parent' => 'Choose a child below, or open the assignments and messages in the menu.'][$role];
    echo '</p>'
        . '<a class="button" href="' . ($role === 'teacher' ? '/new-assignment' : '/assignments') . '">'
        . ($role === 'teacher' ? 'Set new work' : 'View schoolwork') . ' '
        . '<span aria-hidden="true">→</span>'
        . '</a>'
        . '</section>';
    echo '<div class="summary-grid">'
        . '<section class="panel">'
        . '<p class="eyebrow">SCHOOLWORK</p>'
        . '<p class="number">' . count($assignments) . '</p>'
        . '<h2>Assignments to view</h2>'
        . '<p>All the work shared with you, in due order.</p>'
        . '</section>'
        . '<section class="panel">'
        . '<p class="eyebrow">CONVERSATIONS</p>'
        . '<p class="number">' . count($messages) . '</p>'
        . '<h2>Messages to read</h2>'
        . '<p>' . ($role === 'parent' ? 'Your conversations and your child’s shared messages.' : 'Keep questions and answers together.') . '</p>'
        . '</section>'
        . '</div>';
    if ($role === 'parent') {
        echo '<section class="section">'
            . '<h2>Your children</h2>'
            . '<ul class="cards">';
        foreach ($me['children'] as $child) {
            $class = current(array_filter($me['classes'], fn(array $c): bool => in_array($child['id'], array_column($c['pupils'], 'id'), true)));
            echo '<li class="panel" id="person-' . h($child['id']) . '">'
                . '<h3>' . h($child['name']) . '</h3>'
                . '<p>Class ' . h($class['name']) . '</p>'
                . '<a href="/assignments?class=' . h($class['id']) . '">Work for ' . h($child['name']) . '</a>'
                . '</li>';
        }
        echo '</ul>'
            . '</section>';
    } else {
        echo '<section class="section">'
            . '<h2>Your classes</h2>'
            . '<ul class="class-list">';
        foreach ($me['classes'] as $class) {
            echo '<li>'
                . '<a href="/assignments?class=' . h($class['id']) . '">Class ' . h($class['name']) . '</a>'
                . '<span>' . h(implode(', ', array_column($class['teachers'], 'name'))) . '</span>'
                . '</li>';
        }
        echo '</ul>'
            . '</section>';
    }
    return 'Home';
};
return ['menu' => 'Home', 'roles' => ['pupil', 'teacher', 'parent'], 'order' => 0, 'handler' => $handler];
