' Auditoria: With dentro do trecho protegido de um tratador com Resume Next; erro dentro do With.
'@espera A1 = 1
'@espera A2 = depois
'@espera A3 = 1
Sub Teste()
    Dim d As Double, n As Long
    On Error GoTo Trata
    With Range("A1")
        .Value = 1 / d
        .Value = 1
    End With
    Range("A2").Value = "depois"
    Range("A3").Value = n
    Exit Sub
Trata:
    n = n + 1
    Resume Next
End Sub
