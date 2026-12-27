% a percent line; SET $2,999
// a slash line; SET $2,999
/* a C-style line; SET $2,999 */
-- a dashed line; SET $2,999
# a hash line; SET $2,999
* a star line; SET $2,999
; a semicolon line; SET $2,999
(a parenthesized line); SET $2,999
        // an indented slash line; SET $2,999
        * an indented star line; SET $2,999
        ; an indented semicolon line; SET $2,999

Base    IS      100

        LOC     Data_Segment
        GREG    @
Digits  BYTE    "        "
End     BYTE    0
NewLine BYTE    10,0
N00     BYTE    "closed-up ",0
N01     BYTE    "group ",0
N02     BYTE    "spaced ",0
N03     BYTE    "one-sided ",0
N04     BYTE    "names-closed ",0
N05     BYTE    "names-spaced ",0
N06     BYTE    "name-sum ",0
N07     BYTE    "precedence ",0
N08     BYTE    "left-assoc ",0
N09     BYTE    "percent ",0
N10     BYTE    "percent-number ",0
N11     BYTE    "remainder ",0
N12     BYTE    "slashes ",0
N13     BYTE    "c-style ",0
N14     BYTE    "dashes ",0
N15     BYTE    "hash ",0
N16     BYTE    "two-semicolons ",0
N17     BYTE    "words ",0
N18     BYTE    "digits ",0
N19     BYTE    "semi-in-words ",0
N20     BYTE    "semi-in-slashes ",0
N21     BYTE    "separator ",0

        LOC     #100
Main    SET     $2,5*5+100/(2&38)--100*3
        LDA     $4,N00
        SET     $5,$2
        PUSHJ   $3,Emit
        SET     $2, (5 * 5 + 100 / (2 & 38) - -100 * 3) and this is a comment & so is this
        LDA     $4,N01
        SET     $5,$2
        PUSHJ   $3,Emit
        SET     $2, 5 * 5 + 100 / (2 & 38) - -100 * 3 and this is a comment & so is this
        LDA     $4,N02
        SET     $5,$2
        PUSHJ   $3,Emit
        SET     $2, 5 * 5 + 100 / (2 & 38) - -100 * 3 -and this is a comment & so is this
        LDA     $4,N03
        SET     $5,$2
        PUSHJ   $3,Emit
        SET     $2,5*5/(3+2)&1&3&5&Base
        LDA     $4,N04
        SET     $5,$2
        PUSHJ   $3,Emit
        SET     $2, 5 * 5 / 5 & Base
        LDA     $4,N05
        SET     $5,$2
        PUSHJ   $3,Emit
        SET     $2,8 + Base
        LDA     $4,N06
        SET     $5,$2
        PUSHJ   $3,Emit
        SET     $2,2 + 3 * 4
        LDA     $4,N07
        SET     $5,$2
        PUSHJ   $3,Emit
        SET     $2,20 - 5 - 3
        LDA     $4,N08
        SET     $5,$2
        PUSHJ   $3,Emit
        SET     $2,5 % three
        LDA     $4,N09
        SET     $5,$2
        PUSHJ   $3,Emit
        SET     $2,5 % 3
        LDA     $4,N10
        SET     $5,$2
        PUSHJ   $3,Emit
        SET     $2,5%3
        LDA     $4,N11
        SET     $5,$2
        PUSHJ   $3,Emit
        SET     $2,5 // load five
        LDA     $4,N12
        SET     $5,$2
        PUSHJ   $3,Emit
        SET     $2,5 /* load five */
        LDA     $4,N13
        SET     $5,$2
        PUSHJ   $3,Emit
        SET     $2,5 -- load five
        LDA     $4,N14
        SET     $5,$2
        PUSHJ   $3,Emit
        SET     $2,5 # load five
        LDA     $4,N15
        SET     $5,$2
        PUSHJ   $3,Emit
        SET     $2,5 ;; load five
        LDA     $4,N16
        SET     $5,$2
        PUSHJ   $3,Emit
        SET     $2,5 load five
        LDA     $4,N17
        SET     $5,$2
        PUSHJ   $3,Emit
        SET     $2,5 3 apples
        LDA     $4,N18
        SET     $5,$2
        PUSHJ   $3,Emit
        SET     $2,5 load five; SET $2,6
        LDA     $4,N19
        SET     $5,$2
        PUSHJ   $3,Emit
        SET     $2,5 // load five; SET $2,6
        LDA     $4,N20
        SET     $5,$2
        PUSHJ   $3,Emit
        SET     $2,5; SET $2,6
        LDA     $4,N21
        SET     $5,$2
        PUSHJ   $3,Emit
        SET     $255,0
        TRAP    0,Halt,0

Emit    SET     $255,$0
        TRAP    0,Fputs,StdOut
        LDA     $2,End
Digit   DIV     $1,$1,10
        GET     $3,rR
        INCL    $3,'0'
        SUB     $2,$2,1
        STBU    $3,$2,0
        PBNZ    $1,Digit
        SET     $255,$2
        TRAP    0,Fputs,StdOut
        LDA     $255,NewLine
        TRAP    0,Fputs,StdOut
        POP     0,0
