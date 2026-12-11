' Variável de módulo guarda o valor entre chamadas; Static dentro da função também.
'@espera A1 = 3
'@espera A2 = 3
Private contador As Long

Sub Incrementa()
    contador = contador + 1
End Sub

Function Proximo() As Long
    Static n As Long
    n = n + 1
    Proximo = n
End Function

Sub Teste()
    Dim i As Integer, x As Long
    For i = 1 To 3
        Incrementa
        x = Proximo()
    Next i
    Range("A1").Value = contador
    Range("A2").Value = x
End Sub
