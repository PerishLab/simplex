.intel_syntax noprefix
.text
.globl bridge
bridge:
    push rbp
    mov rbp, rsp
    and rsp, -16
    sub rsp, 32
    .byte 0xe8
    .long 0
    mov rsp, rbp
    pop rbp
    ret
.globl probe
probe:
    push rcx
    push rax
    lea rcx, [rsp + 24]
    cmp rax, 4096
    jb tail
walk:
    sub rcx, 4096
    test byte ptr [rcx], 0
    sub rax, 4096
    cmp rax, 4096
    jae walk
tail:
    sub rcx, rax
    test byte ptr [rcx], 0
    pop rax
    pop rcx
    ret
