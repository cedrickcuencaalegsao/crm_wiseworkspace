#!/bin/sh
# Runs Make recipes and colors only the output that goes to a terminal.
crm_trace=0
if [ "$#" -eq 2 ] && [ "$1" = -c ]; then
    case "$2" in
        ": __CRM_MAKE_TRACE__;"*)
            crm_trace=1
            set -- -c "${2#*: __CRM_MAKE_TRACE__;}"
            ;;
    esac
fi
crm_direct() {
    if [ "$crm_trace" = 1 ]; then
        printf '%s\n' "$2"
    fi
    exec /bin/sh "$@"
}

if [ ! -t 1 ] && [ ! -t 2 ]; then
    crm_direct "$@"
fi
if [ -n "$NO_COLOR" ] || [ "$TERM" = dumb ]; then
    crm_direct "$@"
fi
if [ "$#" -ne 2 ] || [ "$1" != -c ] || ! command -v perl >/dev/null 2>&1; then
    crm_direct "$@"
fi
CRM_MAKE_TRACE="$crm_trace" exec perl -x "$0" "$@"

#!perl
use strict;
use warnings;
use Fcntl qw(O_RDWR O_NOCTTY O_NONBLOCK F_GETFL F_SETFL F_SETFD FD_CLOEXEC);
use IO::Select;
use POSIX ();
use Time::HiRes qw(time);

my $command = $ARGV[1];
my $trace = delete $ENV{CRM_MAKE_TRACE};
my $reset = "\e[0m";
my %color = (
    error   => "\e[1;31m",
    warning => "\e[1;33m",
    success => "\e[1;32m",
    normal  => "\e[90m",
);

sub classify {
    my ($text) = @_;
    # The help listing describes commands; keep it as normal text.
    return 'normal' if $text =~ /^make\s+\S/;

    my $t = lc $text;
    $t =~ s/\b(?:0|no)\s+(?:new\s+)?(?:errors?|failures?|failed)\b//g;
    $t =~ s/\b(?:errors?|error_count)\s*[=:]\s*0\b//g;

    my $label = $t;
    $label =~ s/^\s*(?:\[[^\]]*\]\s*)+//;
    $label =~ s/^(?:\S+\s*\|\s*)//; # docker compose service prefix
    return 'error' if $label =~ /^(?:error|fatal|panic|failed|failure)\b/ || $label =~ /\b(?:error|fatal)\s*:/;
    return 'warning' if $label =~ /^(?:warn|warning)\b/;

    return 'error' if index($text, "\xe2\x9c\x97") >= 0 || index($text, "\xe2\x9c\x98") >= 0
                   || index($text, "\xe2\x9d\x8c") >= 0;
    return 'error' if $t =~ /\b(?:errors?|err|failed|failure|failures|fail|fatal|panic|panicked|exception|unhealthy|cancelled|canceled)\b/;
    return 'error' if $t =~ /docker is not installed|docker daemon is not running|docker compose plugin is missing|is empty or still change_me|must be at least 32 characters|fix config\.toml, then run make again|confirmation required|^usage: make add-icon|is missing, create it first/;

    $t =~ s/\b(?:0|no)\s+warnings?\b//g;
    $t =~ s/\bwarnings?\s*[=:]\s*0\b//g;
    return 'warning' if $t =~ /\b(?:warn|warning|warnings|deprecated|deprecation|destructive)\b/;
    return 'warning' if $t =~ /lost its .* mount|tunnel url not ready yet|differed from .*saved it as|type the database name/;

    return 'success' if index($text, "\xe2\x9c\x93") >= 0 || index($text, "\xe2\x9c\x94") >= 0;
    return 'success' if $t =~ /\b(?:success|successful|successfully|succeeded|done|completed|finished|created|confirmed|ok|healthy|passed|started|added|updated|generated|moved)\b/;
    return 'success' if $t =~ /^(?:running at |public at )/;
    return 'success' if $t =~ /schema public recreated|^fixed config\.toml/;

    return 'normal';
}

sub write_all {
    my ($fh, $data) = @_;
    while (length $data) {
        my $n = syswrite($fh, $data);
        if (!defined $n) {
            next if $! == POSIX::EINTR() || $! == POSIX::EAGAIN();
            return;
        }
        return if $n == 0;
        substr($data, 0, $n, '');
    }
}

my ($get_ws, $set_ws);
if ($^O eq 'linux') {
    ($get_ws, $set_ws) = (0x5413, 0x5414);
} elsif ($^O eq 'darwin') {
    ($get_ws, $set_ws) = (0x40087468, 0x80087467);
}

# Use pseudo-terminals so Docker and other tools still see a terminal.
sub open_pty {
    sysopen(my $master, '/dev/ptmx', O_RDWR | O_NOCTTY) or die "ptmx: $!";
    my $name;
    if ($^O eq 'linux') {
        my $n = pack('i', 0);
        defined ioctl($master, 0x80045430, $n) or die "ptn: $!";
        my $unlock = pack('i', 0);
        defined ioctl($master, 0x40045431, $unlock) or die "unlock: $!";
        $name = '/dev/pts/' . unpack('i', $n);
    } elsif ($^O eq 'darwin') {
        defined ioctl($master, 0x20007454, 0) or die "grant: $!";
        defined ioctl($master, 0x20007452, 0) or die "unlock: $!";
        my $buf = "\0" x 128;
        defined ioctl($master, 0x40807453, $buf) or die "name: $!";
        ($name) = split /\0/, $buf, 2;
    } else {
        die "unsupported platform";
    }
    sysopen(my $slave, $name, O_RDWR | O_NOCTTY) or die "slave: $!";
    my $term = POSIX::Termios->new();
    $term->getattr(fileno($slave)) or die "getattr: $!";
    $term->setoflag($term->getoflag() & ~POSIX::OPOST());
    $term->setattr(fileno($slave), POSIX::TCSANOW()) or die "setattr: $!";
    fcntl($master, F_SETFD, FD_CLOEXEC);
    fcntl($slave, F_SETFD, FD_CLOEXEC);
    return ($master, $slave);
}

my @streams;
for my $fd (1, 2) {
    my $orig = $fd == 1 ? \*STDOUT : \*STDERR;
    next unless -t $orig;
    my ($reader, $writer);
    my @p = eval { open_pty() };
    my $pty = @p ? 1 : 0;
    if ($pty) {
        ($reader, $writer) = @p;
    } else {
        if (!pipe($reader, $writer)) {
            # Nothing has run yet, so the original recipe can still run directly.
            close $_->{reader} for @streams;
            close $_->{writer} for @streams;
            exec '/bin/sh', '-c', $command;
        }
        fcntl($reader, F_SETFD, FD_CLOEXEC);
        fcntl($writer, F_SETFD, FD_CLOEXEC);
    }
    my $flags = fcntl($reader, F_GETFL, 0);
    fcntl($reader, F_SETFL, $flags | O_NONBLOCK);
    my $read_fd = fileno($reader);
    push @streams, {
        fd => $fd, orig => $orig, reader => $reader, writer => $writer,
        pty => $pty, read_fd => $read_fd, buf => '', last => time(), open => 1, continuation => undef,
        after_cr => 0,
    };
}

sub resize {
    return unless defined $get_ws;
    for my $s (@streams) {
        next unless $s->{pty} && $s->{open};
        my $ws = "\0" x 8;
        if (defined ioctl($s->{orig}, $get_ws, $ws)) {
            ioctl($s->{reader}, $set_ws, $ws);
        }
    }
}
resize();

my $pid;
my @signals;
for my $sig (qw(INT TERM HUP QUIT)) {
    $SIG{$sig} = sub { push @signals, $sig; };
}
$SIG{WINCH} = sub { resize(); };

$pid = fork();
if (!defined $pid) {
    for my $s (@streams) { close $s->{reader}; close $s->{writer}; }
    $SIG{$_} = 'DEFAULT' for qw(INT TERM HUP QUIT WINCH);
    exec '/bin/sh', '-c', $command;

}
if ($pid == 0) {
    $SIG{$_} = 'DEFAULT' for qw(INT TERM HUP QUIT WINCH);
    for my $s (@streams) {
        my $r = POSIX::dup2(fileno($s->{writer}), $s->{fd});
        POSIX::_exit(127) unless defined $r;
    }
    for my $s (@streams) {
        close $s->{reader};
        close $s->{writer} if fileno($s->{writer}) != $s->{fd};
    }
    exec '/bin/sh', '-c', $command;

}
close $_->{writer} for @streams;

sub emit {
    my ($s, $segment, $ending) = @_;
    $segment =~ s/\e\[[0-9;:]*m//g;
    if (length $segment) {
        my $kind = classify($segment);
        # A delayed remainder of a split line keeps the color of the preceding part
        # only if that remainder has no classification of its own.
        if (defined $s->{continuation} && $kind eq 'normal' && !$s->{prompt}) {
            $kind = $s->{continuation};
        }
        write_all($s->{orig}, $color{$kind} . $segment . $reset . $ending);
        $s->{continuation} = length($ending) ? undef : $kind;
        my $trimmed = $segment;
        $trimmed =~ s/\s+\z//;
        $s->{prompt} = (!length($ending) && $trimmed =~ /[:?>]\z/) ? 1 : 0;
    } elsif (length $ending) {
        write_all($s->{orig}, $ending);
        $s->{continuation} = undef;
    }
}

sub process_buffer {
    my ($s, $flush) = @_;
    while (length $s->{buf}) {
        if ($s->{after_cr}) {
            $s->{after_cr} = 0;
            if (substr($s->{buf}, 0, 1) eq "\n") {
                substr($s->{buf}, 0, 1, '');
                write_all($s->{orig}, "\n");
                next;
            }
        }
        return unless length $s->{buf};
        if ($s->{buf} =~ /\A(.*?)(\r\n|\r|\n)/s) {
            my ($segment, $ending) = ($1, $2);
            substr($s->{buf}, 0, length($segment) + length($ending), '');
            $s->{after_cr} = 1 if $ending eq "\r";
            emit($s, $segment, $ending);
        } else {
            if ($flush) {
                my $segment = $s->{buf};
                $s->{buf} = '';
                emit($s, $segment, '');
            }
            return;
        }
    }
}

sub drain {
    my ($s, $limit) = @_;
    my $count = 0;
    while ($s->{open} && $count < $limit) {
        my $n = sysread($s->{reader}, my $data, 65536);
        if (!defined $n) {
            next if $! == POSIX::EINTR();
            last;
        }
        if ($n == 0) {
            close $s->{reader};
            $s->{open} = 0;
            last;
        }
        $s->{buf} .= $data;
        $s->{last} = time();
        process_buffer($s, 0);
        $count++;
    }
}

if ($trace) {
    if (-t STDOUT) {
        my @parts = split /\n/, $command, -1;
        pop @parts if @parts && $parts[-1] eq '';
        for my $part (@parts) {
            write_all(\*STDOUT, length($part) ? $color{normal} . $part . $reset . "\n" : "\n");
        }
    } else {
        write_all(\*STDOUT, $command . "\n");
    }
}

my $finished = 0;
my $status = 0;
while (1) {
    while (@signals) {
        my $sig = shift @signals;
        # Ctrl+C and Ctrl+\ are sent by the terminal to the whole process group.
        # Forward other termination requests made to this wrapper.
        if ($sig eq 'TERM' || $sig eq 'HUP' || ! -t STDIN) {
            kill $sig, $pid;
        }
    }

    my @ready_list = map { $_->{reader} } grep { $_->{open} } @streams;
    if (@ready_list) {
        my $sel = IO::Select->new(@ready_list);
        my @ready = $sel->can_read(0.1);
        my %ready = map { fileno($_) => 1 } @ready;
        for my $s (@streams) {
            next unless $s->{open} && $ready{$s->{read_fd}};
            # Read one chunk here; a closed PTY reports EIO on Linux.
            my $n = sysread($s->{reader}, my $data, 65536);
            if (defined $n && $n > 0) {
                $s->{buf} .= $data;
                $s->{last} = time();
                process_buffer($s, 0);
            } elsif (!defined $n && ($! == POSIX::EINTR() || $! == POSIX::EAGAIN())) {
                # Retry on the next loop.
            } else {
                close $s->{reader};
                $s->{open} = 0;
            }
        }
    } else {
        Time::HiRes::sleep(0.05);
    }

    # Show prompts that do not end with a newline.
    for my $s (@streams) {
        process_buffer($s, 1) if length $s->{buf} && time() - $s->{last} >= 0.1;
    }

    my $waited = waitpid($pid, POSIX::WNOHANG());
    if ($waited == $pid) {
        $status = $?;
        $finished = 1;
        last;
    }
}

# Give deploy.sh's log tee a moment to finish, without waiting forever for
# background processes that inherited the output streams.
my $deadline = time() + 0.25;
my $quiet = 0;
while (time() < $deadline) {
    my @open = grep { $_->{open} } @streams;
    last unless @open;
    my $received = 0;
    for my $s (@open) {
        while ($s->{open}) {
            my $n = sysread($s->{reader}, my $data, 65536);
            if (defined $n && $n > 0) {
                $received = 1;
                $s->{buf} .= $data;
                process_buffer($s, 0);
                last if time() >= $deadline;
            } elsif (!defined $n && $! == POSIX::EINTR()) {
                next;
            } else {
                if (!defined $n && $! == POSIX::EAGAIN()) {
                    last;
                }
                close $s->{reader};
                $s->{open} = 0;
                last;
            }
        }
    }
    if ($received) {
        $quiet = 0;
    } else {
        $quiet++;
        last if $quiet >= 3;
    }
    last unless grep { $_->{open} } @streams;
    Time::HiRes::sleep(0.01);
}
for my $s (@streams) {
    drain($s, 100);
    process_buffer($s, 1);
    close $s->{reader} if $s->{open};
}

if ($status & 127) {
    my $sig = $status & 127;
    for my $name (keys %SIG) {
        my $num = POSIX->can("SIG$name");
        if (defined $num) {
            my $value = eval { $num->() };
            if (defined $value && $value == $sig) {
                $SIG{$name} = 'DEFAULT';
                kill $sig, $$;
                last;
            }
        }
    }
    exit(128 + $sig);
}
exit($status >> 8);
__END__
