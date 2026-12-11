' Resume Rotulo: o tratador anota o erro e vai para a saída, que faz a limpeza.
'@espera A1 = 13
'@espera A2 = limpou
'@espera A3 = 
Sub Teste()
    Dim n As Long
    On Error GoTo Trata
    n = CLng("abc")
    Range("A3").Value = "nunca"
Sair:
    Range("A2").Value = "limpou"
    Exit Sub
Trata:
    Range("A1").Value = Err.Number
    Resume Sair
End Sub
