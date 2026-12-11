' On Error GoTo com tratador no fim, Resume Next e Exit Sub antes do rótulo.
'@pendente Resume Next dentro do tratador do On Error GoTo não volta para a linha depois do erro
'@espera A1 = antes
'@espera A2 = 13
'@espera A3 = depois
'@espera A4 = 
Sub Teste()
    Dim n As Long
    On Error GoTo Trata
    Range("A1").Value = "antes"
    n = CLng("abc")
    Range("A3").Value = "depois"
    Exit Sub
Trata:
    Range("A2").Value = Err.Number
    Resume Next
    Range("A4").Value = "nunca"
End Sub
