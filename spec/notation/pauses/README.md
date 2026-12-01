# Pauses

**Last modified:** [Git history](https://github.com/TalkBank/chatter/commits/main/spec/notation/pauses/README.md)

An unfilled pause is written in parentheses on the main tier: `(.)`, a
longer `(..)` and a very long `(...)`, or a timed pause giving its length.
A timed pause holds optional minutes and a colon, then seconds, a decimal
point and optional parts of a second: `(2.)`, `(0.5)`, `(1:05.15)`. The
seconds may be left out before parts of a second, so `(.5)` is half a
second and `(1:.5)` a minute and half a second; the digit after the point
keeps `(.5)` apart from `(.)`. A colon with no minutes before it, or a
point with no digit on either side, is not a timed pause (E316).

## Why

The CHAT manual writes minutes before the colon, seconds after it and parts
of a second after the point, and leaves the colon out when there are no
minutes. Its examples always write the seconds (`(0.5)` for half a second),
but nothing in the notation needs them, the reading of `(.5)` is
unambiguous, and CLAN CHECK accepts it; Chatter follows CHECK. CHECK also
accepts an empty minutes field before the colon (`(:5.)`) and minutes with
neither seconds nor a fraction (`(1:.)`); Chatter is stricter there, since
the manual's rule for no minutes is to leave the colon out, and `(1:.)`
writes no part of a minute at all.

This page is the main tier and `%flo`. A pause on `%pho` or `%mod` is
spelled as the Phon specification writes it, with the seconds (E773).

CHAT manual:
[Pauses](https://talkbank.org/0info/manuals/CHAT.html#Pause_Marker).

## Examples

| File | What it shows | Must report |
| --- | --- | --- |
| `seconds-and-fraction.cha` | `(0.5)` and `(2.)` | nothing |
| `fraction-of-a-second.cha` | `(.5)`: the seconds left out before the fraction | nothing |
| `minutes-and-a-fraction-of-a-second.cha` | `(1:.5)` | nothing |
| `an-empty-minutes-field.cha` | `(:5.)`: a colon with no minutes | E316 line 6 |
| `no-digits-after-the-minutes.cha` | `(1:.)`: neither seconds nor a fraction | E316 line 6 |
