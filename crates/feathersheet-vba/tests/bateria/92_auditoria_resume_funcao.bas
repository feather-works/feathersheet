' Auditoria: Function com tratador e Resume Next devolve o valor que o tratador pôs; Exit For no trecho protegido.
'@espera A1 = -1
'@espera A2 = 5
'@espera A3 = 3
'@espera A4 = 1
Function Divide(n As Double, d As Double) As Double
    On Error GoTo Trata
    Divide = n / d
    Exit Function
Trata:
    Divide = -1
    Resume Next
End Function
Function Conta() As Long
    Dim i As Long, z As Long, k As Long
    On Error GoTo Trata
    For i = 1 To 10
        If i = 4 Then Exit For
        k = k + 1
    Next i
    Conta = k
    Exit Function
Trata:
    Resume Next
End Function
Sub Teste()
    Range("A1").Value = Divide(10, 0)
    Range("A2").Value = Divide(10, 2)
    Range("A3").Value = Conta()
    Range("A4").Value = 1
End Sub
